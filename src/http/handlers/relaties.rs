// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The relaties of the vereniging: who owes it and whom it owes (#973).

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use opencash_money::Cents;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::http::table::{self, Dir, Facet, TableQuery};
use crate::models::relatie::open_items;
use crate::models::{
    Account, AccountId, BankLine, BoekjaarId, Boekjaren, Bookable, Document, DocumentId, LedgerPolicy, Locale, Open,
    Relatie, RelatieForm, RelatieId, RelatieKind, User, UserId, today, typed_iban,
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

/// The columns the relaties sort on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Sort {
    #[default]
    Naam,
    Soort,
    TeOntvangen,
    TeBetalen,
}

/// What a relatie has open today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Openstaand {
    TeOntvangen,
    TeBetalen,
}

/// Whether a relatie is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Actief,
    Inactief,
}

/// The sort and the facets of the relaties: their kinds, what they have open and whether they are
/// active, the active ones only unless the query names a status.
#[laravel::query]
pub struct ListQuery {
    #[default]
    pub sort: Sort,
    #[default]
    pub soort: Vec<RelatieKind>,
    #[default]
    pub openstaand: Vec<Openstaand>,
    #[default]
    pub status: Vec<Status>,
}

/// A relatie the list shows.
struct Row {
    relatie: Relatie,
    name: String,
    owed: Open,
}

/// The facet values of what is open.
fn openstaand(owed: Open) -> Vec<Openstaand> {
    let mut values = Vec::with_capacity(2);
    if owed.receivable != 0 {
        values.push(Openstaand::TeOntvangen);
    }
    if owed.payable != 0 {
        values.push(Openstaand::TeBetalen);
    }
    values
}

/// Lists the relaties with what each owes and is owed today, a page at a time, with the count of
/// each facet value, and the open items without a relatie on the last page of the whole list.
// NOTE: the names and member numbers are encrypted per vereniging, so a search decrypts them, as the
// search of Boekingen does (#124); an exact IBAN or e-mail address matches its blind index
// (docs/ARCHITECTURE.md 4.1).
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(list): Query<TableQuery>,
    Query(facets): Query<ListQuery>,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let search = list.search();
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
    let sorted = list.sorted(facets.sort, Dir::Asc);
    let mut soort = Facet::of(facets.soort);
    let mut open = Facet::of(facets.openstaand);
    let mut status = Facet::of(facets.status).or(&[Status::Actief]);
    let mut owed_by = open_items(vereniging, today()?).await?;
    let relaties = Relatie::query()
        .filter(Relatie::vereniging_id.eq(vereniging))
        .get()
        .await?;
    let mut rows = Vec::with_capacity(relaties.len());
    for relatie in relaties {
        let owed = owed_by.remove(&Some(relatie.id)).unwrap_or_default();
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
        let values = (
            [relatie.kind],
            openstaand(owed),
            [if relatie.inactive {
                Status::Inactief
            } else {
                Status::Actief
            }],
        );
        let keeps = [soort.keeps(&values.0), open.keeps(&values.1), status.keeps(&values.2)];
        if table::others(&keeps, 0) {
            soort.count(&values.0);
        }
        if table::others(&keeps, 1) {
            open.count(&values.1);
        }
        if table::others(&keeps, 2) {
            status.count(&values.2);
        }
        if keeps.iter().all(|keeps| *keeps) {
            rows.push(Row { relatie, name, owed });
        }
    }
    // Rows with the same amount or kind keep the order of their names.
    rows.sort_by_cached_key(|row| table::natural(&row.name));
    match sorted.column {
        Sort::Naam => sorted.sort_by(&mut rows, |row| table::natural(&row.name)),
        Sort::Soort => sorted.sort_by(&mut rows, |row| row.relatie.kind as u8),
        Sort::TeOntvangen => sorted.sort_by(&mut rows, |row| row.owed.receivable),
        Sort::TeBetalen => sorted.sort_by(&mut rows, |row| row.owed.payable),
    }
    let rows: Vec<_> = rows
        .into_iter()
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
    let total = rows.len();
    let counts = serde_json::Map::from_iter([
        ("soort".to_owned(), soort.json()),
        ("openstaand".to_owned(), open.json()),
        ("status".to_owned(), status.json()),
    ]);
    let (rows, state) = list.page(rows, &sorted, counts)?;
    let last = u64::try_from(total)? <= list.page.saturating_mul(list.per_page);
    let overig = owed_by.remove(&None).filter(|owed| {
        last && search.is_none()
            && !soort.picked()
            && status.keeps(&[Status::Actief])
            && open.keeps(&openstaand(*owed))
            && !owed.settled()
    });

    Ok(inertia::render(
        "Relaties/Index",
        props! {
            rows,
            overig,
            table => state,
            canConfigure => user.can(LedgerPolicy::configure, ()).await?,
        },
    ))
}

/// The facets of a relatie's lines: the boekjaren and the accounts they are on; the lines sort on
/// their date only, since each carries the saldo after it.
#[laravel::query]
pub struct ShowQuery {
    #[default]
    pub sort: LineSort,
    #[default]
    pub boekjaar: Vec<BoekjaarId>,
    #[default]
    pub rekening: Vec<AccountId>,
}

/// The column a relatie's lines sort on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum LineSort {
    #[default]
    Datum,
}

/// Shows a relatie with its open items today and its lines as a data table, each with the saldo
/// of the relatie after it and the documents of its entry, and the totals of the lines it keeps.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<RelatieId>,
    Query(table): Query<TableQuery>,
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
    let wanted = table.search().map(str::to_lowercase);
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
        .collect();
    let used: Vec<_> = accounts
        .iter()
        .filter(|account| history.iter().any(|line| line.account == account.id))
        .collect();
    let mut boekjaar = Facet::new(asked.boekjaar, years.iter().map(|year| year.id).collect());
    let mut rekening = Facet::new(asked.rekening, used.iter().map(|account| account.id).collect());
    let (mut saldo, mut debit, mut credit) = (Cents::ZERO, Cents::ZERO, Cents::ZERO);
    let mut lines = Vec::new();
    for line in history {
        let cents = Cents::new(line.cents)?;
        saldo = saldo.checked_add(cents)?;
        if wanted
            .as_ref()
            .is_some_and(|wanted| !line.description.to_lowercase().contains(wanted))
        {
            continue;
        }
        let keeps = [boekjaar.keeps(&[line.boekjaar]), rekening.keeps(&[line.account])];
        if table::others(&keeps, 0) {
            boekjaar.count(&[line.boekjaar]);
        }
        if table::others(&keeps, 1) {
            rekening.count(&[line.account]);
        }
        if !keeps.iter().all(|keeps| *keeps) {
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
            "account": account.map(|account| account_label(account, english)),
            "cents": line.cents,
            "saldo": saldo.get(),
            "documents": line.documents.iter().map(|&id| {
                let id = DocumentId::from(id);
                json!({ "id": id, "name": names.get(&id) })
            }).collect::<Vec<_>>(),
        }));
    }
    let sorted = table.sorted(asked.sort, Dir::Asc);
    // The history comes the oldest first.
    if sorted.dir == Dir::Desc {
        lines.reverse();
    }
    let facets = serde_json::Map::from_iter([
        ("boekjaar".to_owned(), boekjaar.json()),
        ("rekening".to_owned(), rekening.json()),
    ]);
    let (rows, state) = table.page(lines, &sorted, facets)?;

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
            rows,
            table => state,
            totals => json!({ "debit": debit.get(), "credit": credit.get(), "net": debit.checked_sub(credit)?.get() }),
            years => years.iter().map(|year| json!({ "id": year.id, "label": year.label() })).collect::<Vec<_>>(),
            accounts => used
                .iter()
                .map(|account| json!({ "id": account.id, "label": account_label(account, english) }))
                .collect::<Vec<_>>(),
            canConfigure => user.can(LedgerPolicy::configure, ()).await?,
        },
    ))
}

/// An account as a line shows it: "1300 Debiteuren".
fn account_label(account: &Bookable, english: bool) -> String {
    let name = if english { &account.name_en } else { &account.name };
    format!("{} {name}", account.number)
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
