// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The relaties of the vereniging: who owes it and whom it owes (#973).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::relatie::open_items;
use crate::models::{
    Account, LedgerPolicy, Locale, Open, Relatie, RelatieForm, RelatieId, RelatieKind, User, today, typed_iban,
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

/// Lists the relaties with what each owes and is owed today, and the open items without a relatie.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let mut open = open_items(vereniging, today()?).await?;
    let relaties = Relatie::query()
        .filter(Relatie::vereniging_id.eq(vereniging))
        .get()
        .await?;
    let mut rows = Vec::with_capacity(relaties.len());
    for relatie in &relaties {
        let owed = open.remove(&Some(relatie.id)).unwrap_or_default();
        rows.push((
            relatie.decrypt_name().await?,
            json!({
                "id": relatie.id,
                "kind": relatie.kind,
                "inactive": relatie.inactive,
                "receivable": owed.receivable,
                "payable": owed.payable,
            }),
        ));
    }
    rows.sort_by_cached_key(|(name, _)| name.to_lowercase());
    let relaties: Vec<_> = rows
        .into_iter()
        .map(|(name, mut row)| {
            row["name"] = json!(name);
            row
        })
        .collect();

    Ok(inertia::render(
        "Relaties/Index",
        props! {
            relaties,
            overig => open.remove(&None).filter(|owed| !owed.settled()),
            canConfigure => user.can(LedgerPolicy::configure, ()).await?,
        },
    ))
}

/// Shows a relatie with its open items today and its lines.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<RelatieId>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let relatie = Relatie::query()
        .filter(Relatie::vereniging_id.eq(vereniging) & Relatie::id.eq(id))
        .first_or_fail()
        .await?;
    let open: Open = open_items(vereniging, today()?)
        .await?
        .remove(&Some(id))
        .unwrap_or_default();
    let english = matches!(Locale::of(&request), Locale::En);
    let accounts = Account::chart(vereniging, today()?).await?;
    let lines: Vec<_> = relatie
        .history()
        .await?
        .into_iter()
        .map(|line| {
            let account = accounts.iter().find(|account| account.id == line.account);
            json!({
                "entry": line.entry,
                "number": line.number,
                "date": line.booked_on.to_string(),
                "description": line.description,
                "account": account.map(|account| {
                    let name = if english { &account.name_en } else { &account.name };
                    format!("{} {name}", account.number)
                }),
                "cents": line.cents,
            })
        })
        .collect();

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
