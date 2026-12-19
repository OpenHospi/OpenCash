// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use std::collections::{BTreeMap, HashMap};

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::kvk::extract::Outcome;
use crate::models::Locale;
use crate::models::decision::{DecisionKind, DecisionNotice};
use crate::models::report;
use crate::models::{
    BankLine, Begroting, Boekjaar, BoekjaarId, Boekjaren, BtwStatus, BudgetWarning, BudgetWarnings, Concept,
    CongressusInvoice, Declaratie, DeclaratiePolicy, DeclaratieStatus, Document, JournalEntry, JournalEntryId,
    Kostenplaats, KvkExtract, KvkExtractPolicy, LedgerPolicy, PontoConsent, RecurringBooking, RoleKind, RolePolicy,
    StartItem, StartPolicy, TakeoverPolicy, TakeoverRequest, User, Vereniging, VerenigingStatus, today,
};
use opencash_money::Cents;

/// How many of the last entries the overview lists.
const LATEST: u64 = 5;

/// Picks the boekjaar the overview shows, without one the boekjaar that holds today.
#[laravel::query]
pub struct HomeQuery {
    boekjaar: Option<BoekjaarId>,
}

/// Shows the overview of the signed-in user for the chosen boekjaar. Whoever reads the books gets
/// its figures, the commissies, the last entries and, when they book, their work waiting; the
/// kascommissie gets the saldibalans beside the boekjaar before and the contributie, booked and as
/// Congressus invoiced it; a member without a role gets none of the books, only the own open
/// declaraties.
#[laravel::auth::page(home)]
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<HomeQuery>,
    request: Request,
) -> laravel::Result<Page> {
    let auditor = user
        .role()
        .await?
        .is_some_and(|role| role.kind == RoleKind::Kascommissie);
    let (mut ledger, mut kascommissie, mut declaraties) = (None, None, None);
    if auditor || user.can(LedgerPolicy::view, ()).await? {
        let years = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
        if auditor {
            kascommissie = Some(audit(years.shown(), Locale::of(&request)).await?);
        } else {
            ledger = Some(self::ledger(&user, years.shown()).await?);
        }
    } else {
        // A member without a role sees the own declaraties that are not paid or rejected yet.
        let open = Declaratie::own(&user)
            .await?
            .iter()
            .filter(|declaratie| {
                matches!(
                    declaratie.status,
                    DeclaratieStatus::Ingediend | DeclaratieStatus::Goedgekeurd
                )
            })
            .count();
        declaraties = Some(json!({ "open": open, "href": "/declaraties" }));
    }

    Ok(inertia::render(
        "Home",
        props! {
            aanDeSlag => start(&user).await?,
            kvkUittreksel => kvk_extract(&user).await?,
            overname => takeover(&user).await?,
            pontoConsent => PontoConsent::banner(&user).await?,
            ledger,
            kascommissie,
            declaraties,
        },
    ))
}

/// The card that asks a bestuurslid of a pending vereniging for its signed KvK extract, with what
/// the last check found when it did not pass.
async fn kvk_extract(user: &User) -> laravel::Result<Option<Value>> {
    if !user.can(KvkExtractPolicy::upload, ()).await? {
        return Ok(None);
    }
    // A passed extract that does not name its uploader asks a named bestuurder to upload it.
    let last = match KvkExtract::of(user.vereniging_id).await? {
        Some(extract) if extract.outcome == Outcome::Passed => json!("not_bestuurder"),
        Some(extract) => serde_json::to_value(extract.outcome)?,
        None => Value::Null,
    };

    Ok(Some(json!({ "outcome": last })))
}

/// The open takeover request a role holder may object to, with the applicant and the last moment
/// to object.
async fn takeover(user: &User) -> laravel::Result<Option<Value>> {
    if !user.can(TakeoverPolicy::object, ()).await? {
        return Ok(None);
    }
    let Some(request) = TakeoverRequest::open(user.vereniging_id).await? else {
        return Ok(None);
    };
    let until = request.objections_end()?;
    if request.approved_at.is_some() || laravel::now().timestamp() >= until {
        return Ok(None);
    }
    let applicant = request.applicant().await?.or_abort(500)?;

    Ok(Some(json!({
        "name": applicant.name,
        "boardRole": request.board_role,
        "requestedAt": request.requested_at,
        "until": until,
    })))
}

/// The "Aan de slag" list for the penningmeester and the aspirant-penningmeester, until every item
/// is done or skipped.
async fn start(user: &User) -> laravel::Result<Option<Value>> {
    if !user.can(StartPolicy::view, ()).await? {
        return Ok(None);
    }
    let steps = Vereniging::find_or_fail(user.vereniging_id)
        .await?
        .start_steps()
        .await?;
    if steps.iter().all(|step| step.done || step.skipped) {
        return Ok(None);
    }
    let items: Vec<Value> = steps
        .iter()
        .map(|step| {
            let href = match step.item {
                StartItem::Beginbalans => "/beginbalans",
                StartItem::Congressus => "/settings/sign-in",
                StartItem::Mollie => "/settings/koppelingen/mollie",
                StartItem::Bank => "/te-verwerken",
                StartItem::Bestuur => "/settings/users",
            };
            json!({ "item": step.item, "href": href, "done": step.done, "skipped": step.skipped })
        })
        .collect();

    Ok(Some(json!({
        "items": items,
        "canSkip": user.can(LedgerPolicy::configure, ()).await?,
    })))
}

/// The kascommissie's view: the saldibalans of the boekjaar beside the one before, and the
/// contributie booked beside what Congressus invoiced, all read-only.
async fn audit(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Value> {
    let before = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(boekjaar.vereniging_id) & Boekjaar::ends_on.lt(boekjaar.starts_on))
        .order_by(Boekjaar::starts_on.desc())
        .first()
        .await?;
    let earlier = match &before {
        Some(before) => report::saldi(before, boekjaar).await?,
        None => Vec::new(),
    };
    let current = report::saldi(boekjaar, boekjaar).await?;
    // Every account with a saldo in either boekjaar, by number: its saldo now and the one before.
    let mut saldi: BTreeMap<&str, (&report::AccountSaldo, i64, i64)> = BTreeMap::new();
    for saldo in &earlier {
        saldi.insert(&saldo.number, (saldo, 0, saldo.cents.get()));
    }
    for saldo in &current {
        let row = saldi.entry(&saldo.number).or_insert((saldo, 0, 0));
        (row.0, row.1) = (saldo, saldo.cents.get());
    }
    let rows: Vec<_> = saldi
        .into_values()
        .map(|(saldo, cents, previous)| {
            json!({
                "id": saldo.account_id,
                "number": saldo.number,
                "name": match locale {
                    Locale::Nl => &saldo.name,
                    Locale::En => &saldo.name_en,
                },
                "kind": saldo.kind(),
                "debit": cents.max(0),
                "credit": (-cents).max(0),
                "previous": before.is_some().then_some(previous),
            })
        })
        .collect();
    let expected = CongressusInvoice::expected(boekjaar).await?;
    let contributie = report::contributie(boekjaar).await?.map(|contributie| {
        json!({
            "cents": contributie.cents,
            "href": format!("/rapporten/grootboek/{}?boekjaar={}", contributie.account_id, boekjaar.id),
            "expected": expected,
        })
    });

    Ok(json!({
        "previous": before.as_ref().map(Boekjaar::label),
        "contributie": contributie,
        "rows": rows,
    }))
}

/// The figures, the commissies, the last entries and the work waiting, all computed here.
async fn ledger(user: &User, boekjaar: &Boekjaar) -> laravel::Result<Value> {
    let vereniging = user.vereniging_id;
    let result = report::result(boekjaar).await?;
    let can_book = user.can(LedgerPolicy::book, ()).await?;
    let mut todo = Vec::new();
    if can_book {
        if user.can(LedgerPolicy::configure, ()).await? {
            let lines = BankLine::count_waiting(vereniging).await?;
            if lines > 0 {
                todo.push(json!({ "href": "/te-verwerken", "kind": "bankLines", "count": lines }));
            }
        }
        if user.can(LedgerPolicy::configure, ()).await? {
            let declaraties = Declaratie::count_waiting(vereniging).await?;
            if declaraties > 0 {
                todo.push(json!({ "href": "/declaraties/beoordelen", "kind": "declaraties", "count": declaraties }));
            }
        }
        let documenten = Document::unlinked(vereniging).await?;
        if documenten > 0 {
            todo.push(json!({ "href": "/documenten", "kind": "documenten", "count": documenten }));
        }
        let concepten = Concept::count_of(user).await?;
        if concepten > 0 {
            todo.push(json!({ "href": "/boekingen/concepten", "kind": "concepten", "count": concepten }));
        }
    }

    let saldi: HashMap<_, _> = report::kostenplaats_saldi(boekjaar)
        .await?
        .into_iter()
        .map(|saldo| (saldo.kostenplaats_id, saldo))
        .collect();
    let places = Kostenplaats::query()
        .filter(Kostenplaats::vereniging_id.eq(vereniging) & Kostenplaats::is_commissie.eq(true))
        .order_by(Kostenplaats::number)
        .get()
        .await?;
    let mut commissies = Vec::with_capacity(places.len());
    for place in places {
        let saldo = saldi.get(&place.id);
        if !place.active && saldo.is_none() {
            continue;
        }
        commissies.push(json!({
            "id": place.id,
            "number": format!("{:03}", place.number),
            "name": place.decrypt_name().await?,
            "href": format!("/rapporten/kostenplaatsen/{}?boekjaar={}", place.id, boekjaar.id),
            "baten": saldo.map_or(Cents::ZERO, |saldo| saldo.baten),
            "lasten": saldo.map_or(Cents::ZERO, |saldo| saldo.lasten),
            "saldo": saldo.map_or(Cents::ZERO, |saldo| saldo.saldo),
        }));
    }

    let found = JournalEntry::query()
        .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::boekjaar_id.eq(boekjaar.id))
        .order_by(JournalEntry::number.desc())
        .limit(LATEST)
        .get()
        .await?;
    let ids: Vec<JournalEntryId> = found.iter().map(|entry| entry.id).collect();
    let latest = report::entry_summaries(vereniging, &ids).await?;
    let mut descriptions = HashMap::with_capacity(found.len());
    for entry in &found {
        descriptions.insert(entry.id, entry.decrypt_description().await?);
    }
    let names = Kostenplaats::labels(vereniging).await?;
    let entries = latest
        .iter()
        .map(|entry| {
            Ok(json!({
                "id": entry.journal_entry_id,
                "number": boekjaar.entry_number(entry.number),
                "date": entry.booked_on,
                "description": descriptions.get(&entry.journal_entry_id).or_abort(500)?,
                "kostenplaats": entry.kostenplaats_id.and_then(|id| names.get(&id)),
                "cents": entry.cents,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    // The lasten booked against the begrote lasten of the current version, Onvoorzien included,
    // and how many kostenplaatsen are near or over their budget.
    let budget = match Begroting::current(boekjaar).await? {
        Some(version) => {
            let total = version
                .lines()
                .await?
                .values()
                .try_fold(version.onvoorzien, |sum, line| sum.checked_add(line.lasten))?;
            // NOTE: no specification governs this: our own design; the share rounds down to a whole
            // percent, so the bar never shows a budget as used before it is.
            let percent = if total > Cents::ZERO {
                result.lasten.max(Cents::ZERO).get().checked_mul(100).or_abort(500)? / total.get()
            } else {
                0
            };
            let warnings = BudgetWarnings::of(boekjaar).await?;
            let count = |wanted: BudgetWarning| {
                warnings
                    .lasten
                    .keys()
                    .filter(|&&id| warnings.of_kostenplaats(id) == Some(wanted))
                    .count()
            };
            Some(json!({
                "booked": result.lasten,
                "total": total,
                "percent": percent,
                "near": count(BudgetWarning::Near),
                "over": count(BudgetWarning::Over),
            }))
        }
        None => None,
    };

    Ok(json!({
        "canBook": can_book,
        "figures": {
            "money": report::money(boekjaar).await?,
            "receivable": report::receivable(boekjaar, today()?).await?,
            "result": result.saldo,
            "lasten": result.lasten,
            "budget": budget,
        },
        "todo": todo,
        "commissies": commissies,
        "entries": entries,
    }))
}

/// Describes the frame of the app for `user`: the vereniging, the user and the pages they may open.
///
/// # Errors
///
/// Returns the database's error, or a key error when the person fields do not decrypt.
pub async fn shell(user: &User) -> laravel::Result<Value> {
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let person = user.person().await?;
    let mut items = vec![json!({ "href": "/home", "page": "overzicht" })];
    if user.can(LedgerPolicy::view, ()).await? {
        let mut children = Vec::new();
        // Te verwerken is the penningmeester's list, which the aspirant-penningmeester reads too.
        let kind = user.role().await?.map(|role| role.kind);
        if matches!(kind, Some(RoleKind::Penningmeester | RoleKind::AspirantPenningmeester)) {
            let mut count = BankLine::count_waiting(user.vereniging_id).await?;
            if user.can(LedgerPolicy::configure, ()).await? {
                let due = RecurringBooking::due(user.vereniging_id, today()?).await?.len();
                count = count.checked_add(u64::try_from(due)?).or_abort(500)?;
            }
            children.push(json!({ "href": "/te-verwerken", "page": "teVerwerken", "count": count }));
        }
        // Concepten are the own drafts of whoever books.
        if user.can(LedgerPolicy::book, ()).await? {
            let count = Concept::count_of(user).await?;
            children.push(json!({ "href": "/boekingen/concepten", "page": "concepten", "count": count }));
        }
        if user.can(LedgerPolicy::configure, ()).await? {
            children.push(json!({ "href": "/boekingen/terugkerend", "page": "terugkerend" }));
        }
        let mut boekingen = json!({ "href": "/boekingen", "page": "boekingen" });
        if !children.is_empty() {
            boekingen["children"] = json!(children);
        }
        items.push(boekingen);
        let mut documenten = json!({ "href": "/documenten", "page": "documenten" });
        if user.can(LedgerPolicy::book, ()).await? {
            documenten["count"] = json!(Document::unlinked(user.vereniging_id).await?);
        }
        items.push(documenten);
        items.push(json!({ "href": "/vaste-activa", "page": "vasteActiva" }));
        items.push(json!({ "href": "/relaties", "page": "relaties" }));
    }
    // Every member hands in declaraties; whoever reads them all sees the queue as well.
    let mut declaraties = json!({ "href": "/declaraties", "page": "declaraties" });
    let mut children = Vec::new();
    if user.can(DeclaratiePolicy::view_any, ()).await? {
        let count = Declaratie::count_waiting(user.vereniging_id).await?;
        children.push(json!({ "href": "/declaraties/beoordelen", "page": "beoordelen", "count": count }));
        children.push(json!({ "href": "/declaraties/alle", "page": "alleDeclaraties" }));
    }
    // NOTE: docs/ARCHITECTURE.md 6.1: the bestuur, the kascommissie and the aspirant-penningmeester
    // see the register of payments to people.
    if user.can(LedgerPolicy::view, ()).await? {
        // NOTE: decision on #131 (2026-12-18): every role reads the payment files; the
        // penningmeester pays.
        children.push(json!({ "href": "/declaraties/uitbetalen", "page": "uitbetalen" }));
        children.push(json!({ "href": "/betalingen-aan-personen", "page": "betalingenAanPersonen" }));
    }
    if !children.is_empty() {
        declaraties["children"] = json!(children);
    }
    items.push(declaraties);
    if user.can(LedgerPolicy::view, ()).await? {
        let mut rapporten = vec![
            json!({ "href": "/rapporten/grootboek", "page": "grootboek" }),
            json!({ "href": "/rapporten/saldibalans", "page": "saldibalans" }),
            json!({ "href": "/rapporten/balans", "page": "balans" }),
            json!({ "href": "/rapporten/openstaande-posten", "page": "openstaandePosten" }),
            json!({ "href": "/rapporten/reserves", "page": "reserves" }),
            json!({ "href": "/rapporten/staat-van-baten-en-lasten", "page": "resultaat" }),
            json!({ "href": "/rapporten/kostenplaatsen", "page": "kostenplaatsRapport" }),
        ];
        if BtwStatus::plichtig_since(user.vereniging_id).await?.is_some() {
            rapporten.push(json!({ "href": "/rapporten/btw", "page": "btw" }));
            rapporten.push(json!({ "href": "/rapporten/herziening", "page": "herziening" }));
        }
        items.push(json!({ "page": "rapporten", "children": rapporten }));
        items.push(json!({ "href": "/jaarafsluiting", "page": "jaarafsluiting" }));
    }
    let mut navigation = vec![json!({ "items": items })];
    let settings = if user.can(RolePolicy::view, ()).await? {
        Some("/settings/users")
    } else if user.can(LedgerPolicy::view, ()).await? {
        Some("/settings/kostenplaatsen")
    } else {
        None
    };
    if let Some(href) = settings {
        navigation.push(json!({ "end": true, "items": [{ "href": href, "page": "instellingen" }] }));
    }
    // NOTE: docs/ARCHITECTURE.md 4.11: everything works until the end date, then 30 days read-only.
    let role = user.role().await?.map(|role| role.kind);
    let last = async |kind| DecisionNotice::last(vereniging.id, kind).await;
    let banner = if vereniging.status == VerenigingStatus::Suspended {
        let reason = last(DecisionKind::Suspended).await?.and_then(|notice| notice.reason);
        Some(json!({ "kind": "suspended", "reason": reason }))
    } else if vereniging.status == VerenigingStatus::Pending {
        // NOTE: docs/ARCHITECTURE.md 4.3: the penningmeester answers the team's question here.
        let can_answer = user.can(LedgerPolicy::configure, ()).await?;
        let question = last(DecisionKind::Question).await?.map(|notice| {
            json!({
                "id": notice.id,
                "text": notice.reason,
                "answered": notice.answer.is_some(),
                "canAnswer": can_answer,
            })
        });
        let extract = user.can(KvkExtractPolicy::upload, ()).await?;
        Some(json!({ "kind": "pending", "question": question, "extract": extract }))
    } else if vereniging.status == VerenigingStatus::Rejected
        && let Some(received) = vereniging.objection_received_on().await?
    {
        // NOTE: verwerkersovereenkomst artikel 15 lid 6: nothing goes while the bezwaar runs, so
        // the banner names no last day.
        let reason = last(DecisionKind::Rejected).await?.and_then(|notice| notice.reason);
        Some(json!({ "kind": "objection", "reason": reason, "date": received }))
    } else if let Some(until) = vereniging.read_only_until(today()?)?
        && vereniging.status == VerenigingStatus::Rejected
    {
        let reason = last(DecisionKind::Rejected).await?.and_then(|notice| notice.reason);
        Some(json!({ "kind": "rejected", "reason": reason, "date": until }))
    } else if let Some(until) = vereniging.read_only_until(today()?)? {
        Some(json!({ "kind": "readonly", "date": until }))
    } else {
        vereniging.leaves_on.map(|on| json!({ "kind": "leaving", "date": on }))
    };
    // The boekjaar is the app's context for whoever reads the books or every declaratie.
    let boekjaar = if role == Some(RoleKind::Kascommissie)
        || user.can(LedgerPolicy::view, ()).await?
        || user.can(DeclaratiePolicy::view_any, ()).await?
    {
        Some(Boekjaren::of(vereniging.id, None).await?.props()?)
    } else {
        None
    };
    let read_only = match role {
        Some(RoleKind::Kascommissie) => Some("kascommissie"),
        Some(RoleKind::AspirantPenningmeester) => Some("aspirant"),
        _ => None,
    };

    Ok(json!({
        "vereniging": vereniging.name,
        "user": { "name": person.name, "email": person.email },
        "account": "/account/passkeys",
        "banner": banner,
        "readOnly": read_only,
        "navigation": navigation,
        "boekjaar": boekjaar,
    }))
}
