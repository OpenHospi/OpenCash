// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The relaties of the vereniging: who owes it and whom it owes (#973).

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::pagination::{self, Paginator};
use laravel::prelude::*;
use laravel::validation::invalid;
use opencash_money::Cents;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::models::relatie::open_items;
use crate::models::{
    Account, BankLine, BoekjaarId, Boekjaren, Document, DocumentId, LedgerPolicy, Locale, Open, Relatie, RelatieForm,
    RelatieId, RelatieKind, User, UserId, today, typed_iban,
};

// NOTE: laravel-rust 0.4 validation.md, "Custom messages and labels": each message is a key of
// the frontend's `validation` messages, translated in the user's language.
#[laravel::input]
#[derive(rmcp::schemars::JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
#[validate(authenticated)]
pub struct RelatieInput {
    #[validate(required.message("required"), max_length(200).message("nameLength"))]
    name: String,
    kind: RelatieKind,
    #[validate(max_length(42).message("iban"))]
    iban: Option<String>,
}

impl RelatieInput {
    /// Reads the form, with its IBAN parsed.
    pub(crate) fn apply<'a>(&'a self, iban: Option<&'a opencash_bank::Iban>) -> RelatieForm<'a> {
        RelatieForm {
            name: &self.name,
            kind: self.kind,
            iban,
        }
    }

    /// Parses the typed IBAN; an empty field names none.
    pub(crate) fn iban(&self) -> laravel::Result<Option<opencash_bank::Iban>> {
        match self.iban.as_deref().map(str::trim).filter(|typed| !typed.is_empty()) {
            Some(typed) => match typed_iban(typed) {
                Some(iban) => Ok(Some(iban)),
                None => invalid!(iban => "iban"),
            },
            None => Ok(None),
        }
    }
}

const PER_PAGE: u64 = 50;

/// Which relaties the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Filter {
    #[default]
    Alle,
    /// Something open today.
    Openstaand,
    Leden,
    NietLeden,
}

/// How the list is sorted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Naam,
    /// The most open first.
    Open,
}

/// What the list searches for, which relaties it shows and how it sorts them.
#[laravel::query]
pub struct ListQuery {
    #[validate(max_length(200))]
    pub zoek: Option<String>,
    pub filter: Option<Filter>,
    /// Shows the inactive relaties with nothing open too.
    pub inactief: Option<bool>,
    pub sorteer: Option<Sort>,
}

/// A relatie the list shows.
struct Row {
    relatie: Relatie,
    name: String,
    owed: Open,
}

/// Lists the relaties with what each owes and is owed today, 50 a page, and the open items without a
/// relatie on the last page of the whole list.
// NOTE: the names and member numbers are encrypted per vereniging, so a search decrypts them, as the
// search of Boekingen does (#124); an exact IBAN or e-mail address matches its blind index
// (docs/ARCHITECTURE.md 4.1).
pub async fn index(Authenticated(user): Authenticated<User>, Query(list): Query<ListQuery>) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let search = list.zoek.as_deref().map(str::trim).filter(|search| !search.is_empty());
    let (filter, inactive, sort) = (
        list.filter.unwrap_or_default(),
        list.inactief.unwrap_or_default(),
        list.sorteer.unwrap_or_default(),
    );
    let iban = match search.and_then(typed_iban) {
        Some(iban) => Some(BankLine::index_of_counterparty(vereniging, iban.as_str()).await?),
        None => None,
    };
    let users: Vec<UserId> = match search.filter(|search| search.contains('@')) {
        Some(email) => {
            let index = User::index_of_email(vereniging, email).await?;
            User::query()
                .filter(User::vereniging_id.eq(vereniging) & User::email_index.eq(index))
                .get()
                .await?
                .into_iter()
                .map(|user| user.id)
                .collect()
        }
        None => Vec::new(),
    };
    let wanted = search.map(str::to_lowercase);
    let mut open = open_items(vereniging, today()?).await?;
    let relaties = Relatie::query()
        .filter(Relatie::vereniging_id.eq(vereniging))
        .get()
        .await?;
    let mut rows = Vec::with_capacity(relaties.len());
    for relatie in relaties {
        let owed = open.remove(&Some(relatie.id)).unwrap_or_default();
        let shown = match filter {
            Filter::Alle => true,
            Filter::Openstaand => !owed.settled(),
            Filter::Leden => relatie.kind == RelatieKind::Lid,
            Filter::NietLeden => relatie.kind != RelatieKind::Lid,
        };
        // An inactive relatie that still owes or is owed stays in the list.
        if !shown || (relatie.inactive && owed.settled() && !inactive) {
            continue;
        }
        let name = relatie.decrypt_name().await?;
        if let Some(wanted) = &wanted {
            let found = name.to_lowercase().contains(wanted)
                || (iban.is_some() && relatie.iban_index == iban)
                || relatie.user_id.is_some_and(|id| users.contains(&id))
                || relatie
                    .decrypt_member_number()
                    .await?
                    .is_some_and(|number| number.to_lowercase().contains(wanted));
            if !found {
                continue;
            }
        }
        rows.push(Row { relatie, name, owed });
    }
    rows.sort_by_cached_key(|row| row.name.to_lowercase());
    if sort == Sort::Open {
        rows.sort_by_key(|row| std::cmp::Reverse(row.owed.receivable.abs().saturating_add(row.owed.payable.abs())));
    }
    let total = u64::try_from(rows.len())?;
    let page = pagination::current_page();
    let skip = usize::try_from(page.saturating_sub(1).saturating_mul(PER_PAGE))?;
    let listed: Vec<_> = rows
        .into_iter()
        .skip(skip)
        .take(usize::try_from(PER_PAGE)?)
        .map(|row| {
            json!({
                "id": row.relatie.id,
                "name": row.name,
                "kind": row.relatie.kind,
                "inactive": row.relatie.inactive,
                "receivable": row.owed.receivable,
                "payable": row.owed.payable,
            })
        })
        .collect();
    let page = Paginator::new(listed, total, PER_PAGE, page);
    let last = page.current_page() >= page.last_page();
    let overig = open.remove(&None).filter(|owed| {
        last && search.is_none() && matches!(filter, Filter::Alle | Filter::Openstaand) && !owed.settled()
    });

    Ok(inertia::render(
        "Relaties/Index",
        props! {
            relaties => page.items(),
            overig,
            page => json!({ "current": page.current_page(), "last": page.last_page(), "total": page.total() }),
            query => json!({ "zoek": search, "filter": filter, "inactief": inactive, "sorteer": sort }),
            canConfigure => user.can(LedgerPolicy::configure, ()).await?,
        },
    ))
}

/// Picks the boekjaar whose lines the relatie page shows, all without one, and a text in their
/// descriptions.
#[laravel::query]
pub struct ShowQuery {
    pub boekjaar: Option<BoekjaarId>,
    #[validate(max_length(200))]
    pub zoek: Option<String>,
}

/// Shows a relatie with its open items today and its lines, of one boekjaar or all, each with the
/// saldo of the relatie after it and the documents of its entry.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<RelatieId>,
    Query(asked): Query<ShowQuery>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let relatie = Relatie::query()
        .filter(Relatie::vereniging_id.eq(vereniging) & Relatie::id.eq(id))
        .first_or_fail()
        .await?;
    let boekjaren = Boekjaren::all(vereniging).await?;
    if let Some(asked) = asked.boekjaar {
        boekjaren.iter().find(|boekjaar| boekjaar.id == asked).or_abort(404)?;
    }
    let search = asked.zoek.as_deref().map(str::trim).filter(|search| !search.is_empty());
    let wanted = search.map(str::to_lowercase);
    let open: Open = open_items(vereniging, today()?)
        .await?
        .remove(&Some(id))
        .unwrap_or_default();
    let english = matches!(Locale::of(&request), Locale::En);
    let accounts = Account::chart(vereniging, today()?).await?;
    let history = relatie.history().await?;
    let ids: Vec<DocumentId> = history
        .iter()
        .flat_map(|line| line.documents.iter().copied().map(DocumentId::from))
        .collect();
    let mut names = HashMap::with_capacity(ids.len());
    for document in Document::query()
        .filter(Document::vereniging_id.eq(vereniging) & Document::id.is_in(&ids))
        .get()
        .await?
    {
        names.insert(document.id, document.decrypt_name().await?);
    }
    let years: Vec<_> = boekjaren
        .iter()
        .filter(|boekjaar| history.iter().any(|line| line.boekjaar == boekjaar.id))
        .map(|boekjaar| json!({ "id": boekjaar.id, "label": boekjaar.label() }))
        .collect();
    let (mut saldo, mut debit, mut credit) = (Cents::ZERO, Cents::ZERO, Cents::ZERO);
    let mut lines = Vec::new();
    for line in history {
        let cents = Cents::new(line.cents)?;
        saldo = saldo.checked_add(cents)?;
        if asked.boekjaar.is_some_and(|boekjaar| boekjaar != line.boekjaar)
            || wanted
                .as_ref()
                .is_some_and(|wanted| !line.description.to_lowercase().contains(wanted))
        {
            continue;
        }
        if line.cents > 0 {
            debit = debit.checked_add(cents)?;
        } else {
            credit = credit.checked_sub(cents)?;
        }
        let account = accounts.iter().find(|account| account.id == line.account);
        let number = boekjaren
            .iter()
            .find(|boekjaar| boekjaar.id == line.boekjaar)
            .zip(line.number)
            .map(|(boekjaar, number)| boekjaar.entry_number(number));
        lines.push(json!({
            "entry": line.entry,
            "number": number,
            "date": line.booked_on.to_string(),
            "description": line.description,
            "account": account.map(|account| {
                let name = if english { &account.name_en } else { &account.name };
                format!("{} {name}", account.number)
            }),
            "cents": line.cents,
            "saldo": saldo.get(),
            "documents": line.documents.iter().map(|&id| {
                let id = DocumentId::from(id);
                json!({ "id": id, "name": names.get(&id) })
            }).collect::<Vec<_>>(),
        }));
    }

    Ok(inertia::render(
        "Relaties/Show",
        props! {
            relatie => json!({
                "id": relatie.id,
                "name": relatie.decrypt_name().await?,
                "kind": relatie.kind,
                "iban": relatie.decrypt_iban().await?,
                "inactive": relatie.inactive,
                "memberNumber": relatie.decrypt_member_number().await?,
                "member": relatie.congressus_member.is_some() || relatie.user_id.is_some(),
            }),
            open,
            lines,
            totals => json!({ "debit": debit.get(), "credit": credit.get(), "net": debit.checked_sub(credit)?.get() }),
            years,
            query => json!({ "boekjaar": asked.boekjaar, "zoek": search }),
            canConfigure => user.can(LedgerPolicy::configure, ()).await?,
        },
    ))
}

/// Adds a supplier, sponsor or other relatie.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<RelatieInput>,
) -> laravel::Result<Redirect> {
    let iban = input.iban()?;
    let relatie = Relatie::add(&user, input.apply(iban.as_ref())).await?;

    Ok(Redirect::to(format!("/relaties/{}", relatie.id)))
}

/// Renames a relatie and sets its kind and IBAN.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<RelatieId>,
    Valid(input): Valid<RelatieInput>,
) -> laravel::Result<Redirect> {
    let iban = input.iban()?;
    Relatie::of(&user, id)
        .await?
        .change(&user, input.apply(iban.as_ref()))
        .await?;

    Ok(Redirect::back())
}

/// Erases the personal data of a relatie; its lines stay, under a removed name.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<RelatieId>,
) -> laravel::Result<Redirect> {
    Relatie::of(&user, id).await?.forget(&user).await?;

    Ok(Redirect::back())
}
