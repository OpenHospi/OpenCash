// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Declaraties: the member's own list with the form to hand one in, and the page of one
//! declaratie (docs/ARCHITECTURE.md 4.5).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use opencash_money::Cents;
use serde_json::{Value, json};

use crate::http::handlers::{journal_entries, te_verwerken};
use crate::models::Locale;
use crate::models::{
    Account, Boekjaar, BtwStatus, Declaratie, DeclaratieId, DeclaratiePolicy, DeclaratieStatus, JournalEntry,
    JournalLine, Kostenplaats, LedgerPolicy, SIMPLIFIED_INVOICE_CENTS, Submission, User, Vereniging, VerenigingId,
};
use crate::rules::{BtwTarief, BtwTariefKind};

/// The page of each declaratie.
pub const DECLARATIES: &str = "/declaraties";

/// Lists the signed-in member's own declaraties, with the form to hand in a new one.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let mut rows = Vec::new();
    for declaratie in Declaratie::own(&user).await? {
        rows.push(json!({
            "id": declaratie.id,
            "href": format!("{DECLARATIES}/{}", declaratie.id),
            "date": declaratie.spent_on,
            "description": declaratie.decrypt_description().await?,
            "cents": declaratie.cents,
            "status": declaratie.status,
            "reason": declaratie.decrypt_reason().await?,
        }));
    }
    // NOTE: ARCHITECTURE 4.5: the IBAN from Congressus fills the form with the member's own name as its
    // holder (Congressus gives none, kennisbank 2637210), and the member confirms both.
    let prefill = match user.decrypt_issuer_iban().await? {
        Some(iban) => Some(json!({ "iban": iban, "holder": user.person().await?.name })),
        None => None,
    };
    // The member reuses the last IBAN only by choosing to; the page shows its last digits.
    let previous = Declaratie::last_payee(&user)
        .await?
        .map(|payee| json!({ "iban": masked(&payee.iban), "holder": payee.holder }));

    Ok(inertia::render(
        "Declaraties/Index",
        props! {
            declaraties => rows,
            previous,
            prefill,
            // An expense before this date asks the member for the reason it comes late.
            lateBefore => Declaratie::late_before(user.vereniging_id).await?,
            deadlineDays => Declaratie::deadline_days(user.vereniging_id).await?,
        },
    ))
}

/// Hands in a declaratie and opens its page.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Submission>,
) -> laravel::Result<Redirect> {
    let declaratie = Declaratie::submit(&user, form).await?;

    Ok(Redirect::to(format!("{DECLARATIES}/{}", declaratie.id)))
}

/// Shows one declaratie: its status, receipt and history, the IBAN in full and its warnings to
/// whoever reads every declaratie, and the review to the penningmeester while it waits.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<DeclaratieId>,
    request: Request,
) -> laravel::Result<Page> {
    let declaratie = Declaratie::of(&user, id).await?;
    let english = matches!(Locale::of(&request), Locale::En);
    let reads_all = user.can(DeclaratiePolicy::view_any, ()).await?;
    let name = async |id| -> laravel::Result<String> {
        let found = User::query()
            .filter(User::vereniging_id.eq(user.vereniging_id) & User::id.eq(id))
            .first_or_fail()
            .await?;
        Ok(found.person().await?.name)
    };
    let submitter = name(declaratie.submitted_by).await?;

    let mut history = vec![json!({ "status": "ingediend", "at": declaratie.submitted_at, "by": submitter })];
    if let (Some(by), Some(at)) = (declaratie.decided_by, declaratie.decided_at) {
        let status = if declaratie.reason.is_some() {
            "afgewezen"
        } else {
            "goedgekeurd"
        };
        history.push(json!({
            "status": status,
            "at": at,
            "by": name(by).await?,
            "reason": declaratie.decrypt_reason().await?,
        }));
    }
    if let Some(paid) = declaratie.paid_entry_id {
        let entry = JournalEntry::query()
            .filter(JournalEntry::vereniging_id.eq(user.vereniging_id) & JournalEntry::id.eq(paid))
            .first_or_fail()
            .await?;
        history.push(json!({ "status": "uitbetaald", "at": entry.posted_at, "by": name(entry.posted_by).await? }));
    }

    let payee = declaratie.payee().await?;
    let iban = match &payee {
        Some(payee) if reads_all => json!({ "shown": te_verwerken::grouped(&payee.iban), "holder": payee.holder }),
        Some(payee) => masked(&payee.iban),
        None => Value::Null,
    };
    let receipt = match declaratie.receipt().await? {
        Some(document) => json!({
            "name": document.decrypt_name().await?,
            "pages": (1..=document.pages)
                .map(|page| format!("{DECLARATIES}/{id}/bon/{page}"))
                .collect::<Vec<_>>(),
        }),
        None => Value::Null,
    };
    let lines = if reads_all {
        lines(&user, &declaratie, english).await?
    } else {
        Vec::new()
    };
    let review = if declaratie.status == DeclaratieStatus::Ingediend
        && declaratie.submitted_by != user.id
        && user.can(LedgerPolicy::configure, ()).await?
    {
        let mut review = choices(user.vereniging_id, english).await?;
        review["assessment"] = assessment(&declaratie).await?;
        review
    } else {
        Value::Null
    };

    Ok(inertia::render(
        "Declaraties/Show",
        props! {
            review,
            declaratie => json!({
                "id": declaratie.id,
                "description": declaratie.decrypt_description().await?,
                "status": declaratie.status,
                "by": submitter,
                "at": declaratie.submitted_at,
                "date": declaratie.spent_on,
                "total": declaratie.cents,
                "kind": declaratie.kind,
                "newIban": reads_all && declaratie.new_iban,
                "lateReason": declaratie.decrypt_late_reason().await?,
                "iban": iban,
                "lines": lines,
                "history": history,
                "receipt": receipt,
            }),
        },
    ))
}

/// What every review of a declaratie chooses from: the lasten accounts, the kostenplaatsen with
/// their subkostenplaatsen, and the vereniging's name for the invoice note.
///
/// # Errors
///
/// Returns the database's error, or a key error when a name does not decrypt.
pub(crate) async fn choices(vereniging: VerenigingId, english: bool) -> laravel::Result<Value> {
    let accounts: Vec<Value> = te_verwerken::ledger_accounts(vereniging, english)
        .await?
        .into_iter()
        .filter(|account| account["kind"] == "lasten")
        .collect();
    Ok(json!({
        "accounts": accounts,
        "kostenplaatsen": journal_entries::kostenplaatsen(vereniging).await?,
        "subkostenplaatsen": journal_entries::subkostenplaatsen(vereniging).await?,
        "vereniging": Vereniging::find_or_fail(vereniging).await?.name,
    }))
}

/// What the review of one declaratie needs on the date of its expense: whether btw applies and its
/// tariffs, the budget room of the boekjaar, whether a simplified invoice will do, and the proposal
/// from the member's last approved declaratie.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn assessment(declaratie: &Declaratie) -> laravel::Result<Value> {
    let vereniging = declaratie.vereniging_id;
    let spent_on = declaratie.spent_on;
    let percent = |kind| BtwTarief::on(kind, spent_on).map(|tarief| tarief.percent);
    // The cost lands in the boekjaar of the expense, so its budget is the one to warn about.
    let boekjaar = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(vereniging) & Boekjaar::starts_on.le(spent_on) & Boekjaar::ends_on.ge(spent_on))
        .first()
        .await?;
    let budgets = match &boekjaar {
        Some(boekjaar) => journal_entries::budgets(boekjaar).await?,
        None => json!({}),
    };
    Ok(json!({
        "btw": BtwStatus::plichtig_on(vereniging, spent_on).await?,
        "tarieven": { "hoog": percent(BtwTariefKind::Hoog), "laag": percent(BtwTariefKind::Laag) },
        "budgets": budgets,
        "simplified": declaratie.cents.get() <= SIMPLIFIED_INVOICE_CENTS,
        "proposal": proposal(declaratie).await?,
    }))
}

/// The kind, account, kostenplaats and subkostenplaats of the member's last approved declaratie,
/// or null for a member without one.
async fn proposal(declaratie: &Declaratie) -> laravel::Result<Value> {
    let vereniging = declaratie.vereniging_id;
    let Some(earlier) = Declaratie::query()
        .filter(
            Declaratie::vereniging_id.eq(vereniging)
                & Declaratie::submitted_by.eq(declaratie.submitted_by)
                & Declaratie::journal_entry_id.is_not_null(),
        )
        .order_by(Declaratie::decided_at.desc())
        .first()
        .await?
    else {
        return Ok(Value::Null);
    };
    let entry = earlier.journal_entry_id.or_abort(500)?;
    // The cost is the largest debit; the deducted btw, when there is any, is a smaller one.
    let Some(cost) = JournalLine::query()
        .filter(
            JournalLine::vereniging_id.eq(vereniging)
                & JournalLine::journal_entry_id.eq(entry)
                & JournalLine::amount.gt(Cents::ZERO),
        )
        .order_by(JournalLine::amount.desc())
        .first()
        .await?
    else {
        return Ok(Value::Null);
    };
    let account = Account::query()
        .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(cost.account_id))
        .first_or_fail()
        .await?;
    Ok(json!({
        "kind": earlier.kind,
        "account": account.number,
        "kostenplaats": cost.kostenplaats_id.map(|id| id.to_string()),
        "subkostenplaats": cost.subkostenplaats_id.map(|id| id.to_string()),
    }))
}

/// The cost and btw lines the approval booked, with their account and kostenplaats.
async fn lines(user: &User, declaratie: &Declaratie, english: bool) -> laravel::Result<Vec<Value>> {
    let Some(entry) = declaratie.journal_entry_id else {
        return Ok(Vec::new());
    };
    let vereniging = user.vereniging_id;
    let names = Kostenplaats::labels(vereniging).await?;
    let booked = JournalLine::query()
        .filter(
            JournalLine::vereniging_id.eq(vereniging)
                & JournalLine::journal_entry_id.eq(entry)
                & JournalLine::amount.gt(Cents::ZERO),
        )
        .order_by(JournalLine::id)
        .get()
        .await?;
    let mut lines = Vec::with_capacity(booked.len());
    for line in booked {
        let account = Account::query()
            .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(line.account_id))
            .first_or_fail()
            .await?;
        let (name, name_en) = account.names().await?;
        lines.push(json!({
            "category": format!("{} {}", account.number, if english { name_en } else { name }),
            "kostenplaats": line.kostenplaats_id.and_then(|id| names.get(&id)),
            "cents": line.amount,
        }));
    }

    Ok(lines)
}

/// Shows an IBAN with only its country, check digits and last four characters.
fn masked(iban: &str) -> Value {
    let end = iban.get(iban.len().saturating_sub(4)..).unwrap_or_default();
    let head = iban.get(..4).unwrap_or_default();
    json!({
        "shown": format!("{head} •••• •••• ••{} {}", end.get(..2).unwrap_or_default(), end.get(2..).unwrap_or_default()),
        "end": end,
    })
}
