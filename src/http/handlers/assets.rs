// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The register of fixed assets (docs/ARCHITECTURE.md 4.12): every role reads it, whoever may
//! book makes an asset of a line and disposes of one, the penningmeester confirms the depreciation.

use std::collections::HashMap;

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::Locale;
use crate::models::{
    Account, AccountId, Asset, AssetError, AssetId, AssetKind, Boekjaar, BoekjaarId, BoekjaarState, Boekjaren,
    JournalEntry, Kostenplaats, KostenplaatsId, LedgerPolicy, NewAsset, Opening, User, today,
};

/// Picks the boekjaar whose depreciation the page proposes, and the disposal to preview.
#[laravel::query]
pub struct RegisterQuery {
    boekjaar: Option<BoekjaarId>,
    afvoeren: Option<AssetId>,
    datum: Option<Date>,
    opbrengst: Option<i64>,
}

/// Shows the register: each asset with its cost, what is written off and its book value, every
/// group against its saldo on the balans, the lines still without an asset, and the proposed
/// depreciation of the boekjaar.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<RegisterQuery>,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let english = matches!(Locale::of(&request), Locale::En);
    let labels = Kostenplaats::labels(vereniging).await?;
    let register = Asset::register(vereniging).await?;
    let groups = Asset::reconcile(vereniging, &register).await?;
    let boekjaren = Boekjaren::of(vereniging, query.boekjaar).await?;
    let numbers: HashMap<BoekjaarId, &Boekjaar> = boekjaren.all.iter().map(|b| (b.id, b)).collect();
    let entry_number = |entry: &JournalEntry| -> laravel::Result<String> {
        Ok(numbers
            .get(&entry.boekjaar_id)
            .or_abort(500)?
            .entry_number(entry.number))
    };
    // NOTE: RGS 3.9: the group's Cae account holds the cumulatieve afschrijvingen, the figure the
    // register calls Afgeschreven; the Vvp account holds the cost the book value comes from.
    let shown = boekjaren.shown().id;
    let ledger = |id: AccountId, number: &str| json!({ "href": format!("/rapporten/grootboek/{id}?boekjaar={shown}"), "number": number });
    let mut names: HashMap<AssetId, String> = HashMap::with_capacity(register.len());
    let mut assets = Vec::with_capacity(register.len());
    for row in &register {
        let asset = &row.asset;
        let name = asset.decrypt_name().await?;
        names.insert(asset.id, name.clone());
        assets.push(json!({
            "id": asset.id,
            "name": name,
            "kind": asset.kind,
            "purchased": asset.in_use_on,
            "cost": asset.cost,
            "years": asset.life_years,
            "residual": asset.residual,
            "depreciated": row.depreciated,
            "bookValue": row.book_value,
            "kostenplaats": labels.get(&asset.kostenplaats_id),
            "account": row.account,
            "entry": row.entry,
            "ledger": {
                "depreciated": row.contra.as_ref().map(|(id, number)| ledger(*id, number)),
                "bookValue": ledger(row.account_id, &row.account),
            },
        }));
    }
    let waiting = Asset::pending(vereniging).await?;
    let mut reconciled = Vec::with_capacity(groups.len());
    for group in &groups {
        let (difference, explained) = group.difference(&waiting)?;
        reconciled.push(json!({
            "group": group.group,
            "accounts": group.accounts,
            "register": group.register,
            "ledger": group.ledger,
            "matches": group.matches(),
            "difference": difference,
            "explained": explained,
        }));
    }
    let mut pending = Vec::new();
    for line in waiting {
        let entry = JournalEntry::query()
            .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(line.entry))
            .first_or_fail()
            .await?;
        let (plichtig, btw) = Asset::btw_of_line(vereniging, line.line).await?;
        pending.push(json!({
            "line": line.line,
            "plichtig": plichtig,
            "btw": btw,
            "entry": line.entry,
            "number": entry_number(&entry)?,
            "date": line.booked_on,
            "description": entry.decrypt_description().await?,
            "account": line.account,
            "cents": line.cents,
            "opening": line.opening,
        }));
    }
    let proposal = Asset::proposal(vereniging, boekjaren.shown().id).await?;
    let mut proposed = Vec::with_capacity(proposal.lines.len());
    for line in &proposal.lines {
        proposed.push(json!({
            "asset": names.get(&line.asset),
            "kostenplaats": labels.get(&line.kostenplaats),
            "cents": line.cents,
        }));
    }
    let booked = match proposal.booked {
        Some(id) => {
            let entry = JournalEntry::query()
                .filter(JournalEntry::vereniging_id.eq(vereniging) & JournalEntry::id.eq(id))
                .first_or_fail()
                .await?;
            Some(json!({ "id": id, "number": entry_number(&entry)? }))
        }
        None => None,
    };
    let disposal = match (query.afvoeren, query.datum) {
        (Some(id), Some(on)) => match register.iter().find(|row| row.asset.id == id) {
            Some(row) => {
                let proceeds = query.opbrengst.unwrap_or(0).max(0);
                let (book_value, result) = row.asset.disposal_result(on, proceeds).await?;
                Some(json!({ "id": id, "bookValue": book_value, "proceeds": proceeds, "cents": result }))
            }
            None => None,
        },
        _ => None,
    };
    let can_book = user.can(LedgerPolicy::book, ()).await?;
    let mut accounts = Vec::new();
    if can_book {
        for account in Account::bookable(vereniging, today()?).await? {
            if account.enabled && account.rgs_code.starts_with('B') && !is_asset_group(&account.rgs_code) {
                let name = if english { account.name_en } else { account.name };
                accounts
                    .push(json!({ "value": account.id.to_string(), "label": format!("{} {name}", account.number) }));
            }
        }
    }
    let settings = Asset::settings(vereniging).await?;

    Ok(inertia::render(
        "VasteActiva/Index",
        props! {
            canBook => can_book,
            canConfigure => user.can(LedgerPolicy::configure, ()).await?,
            settings => json!({
                "activeringsgrens": settings.activeringsgrens,
                "afschrijvingstermijn": settings.afschrijvingstermijn,
            }),
            assets,
            groups => reconciled,
            pending,
            depreciation => json!({
                "boekjaar": proposal.boekjaar.id,
                "label": proposal.boekjaar.label(),
                "date": proposal.boekjaar.ends_on,
                "open": proposal.boekjaar.state == BoekjaarState::Open,
                "lines": proposed,
                "total": proposal.lines.iter().try_fold(0_i64, |sum, line| sum.checked_add(line.cents)).or_abort(500)?,
                "booked": booked,
            }),
            accounts,
            disposal,
            kostenplaatsen => if can_book { super::journal_entries::kostenplaatsen(vereniging).await? } else { Vec::new() },
        },
    ))
}

fn is_asset_group(rgs_code: &str) -> bool {
    rgs_code.starts_with("BMva") || rgs_code.starts_with("BIva")
}

/// An asset to make of a line; a beginbalans line also gives its cost, date and depreciation.
#[laravel::input]
#[validate(authenticated)]
pub struct MakeAsset {
    #[validate(required.message("assetLine"))]
    line: i64,
    #[validate(required.message("required"), max_length(200).message("required"))]
    name: String,
    #[validate(one_of([AssetKind::OnroerendeZaak, AssetKind::RoerendeZaak, AssetKind::Investeringsdienst]).message("required"))]
    kind: AssetKind,
    #[validate(required.message("required"))]
    kostenplaats: KostenplaatsId,
    #[validate(min_value(1).message("assetLife"), max_value(50).message("assetLife"))]
    life: i16,
    #[validate(min_value(0).message("assetAmount"))]
    residual: i64,
    #[validate(min_value(0).message("assetAmount"))]
    btw: Option<i64>,
    #[validate(min_value(0).message("assetAmount"))]
    btw_deducted: Option<i64>,
    purchased: Option<Date>,
    #[validate(min_value(1).message("assetAmount"))]
    cost: Option<i64>,
    #[validate(min_value(0).message("assetAmount"))]
    depreciated: Option<i64>,
}

/// Makes an asset of a debit line on an asset account.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<MakeAsset>,
) -> laravel::Result<Redirect> {
    let opening = match (input.purchased, input.cost) {
        (Some(in_use_on), Some(cost)) => Some(Opening {
            in_use_on,
            cost,
            depreciated_before: input.depreciated.unwrap_or(0),
        }),
        _ => None,
    };
    let cost = opening.map_or(i64::MAX, |opening| opening.cost);
    if input.residual > cost || opening.is_some_and(|o| o.depreciated_before > o.cost - input.residual) {
        invalid!(residual => "assetResidual");
    }
    if input.btw_deducted > input.btw {
        invalid!(btw_deducted => "assetBtwDeducted");
    }
    let made = Asset::make(
        &user,
        input.line,
        NewAsset {
            name: input.name,
            kind: input.kind,
            kostenplaats: input.kostenplaats,
            life_years: input.life,
            residual: input.residual,
            btw: input.btw,
            btw_deducted: input.btw_deducted,
            opening,
        },
    )
    .await;
    match made {
        Ok(_) => Ok(Redirect::back()),
        Err(error) => match error.downcast_ref::<AssetError>() {
            Some(AssetError::NotAnAssetLine) => invalid!(line => "assetLine"),
            Some(AssetError::OpeningExceeded) => invalid!(cost => "assetOpening"),
            Some(AssetError::BtwRequired) => match input.btw {
                Some(_) => invalid!(btw_deducted => "required"),
                None => invalid!(btw => "required"),
            },
            _ => Err(error),
        },
    }
}

/// Removes an asset nothing was booked for yet.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<AssetId>,
) -> laravel::Result<Redirect> {
    match Asset::remove(&user, id).await {
        Ok(()) => Ok(Redirect::back()),
        Err(error) if matches!(error.downcast_ref::<AssetError>(), Some(AssetError::Kept)) => {
            invalid!(asset => "assetKept")
        }
        Err(error) => Err(error),
    }
}
