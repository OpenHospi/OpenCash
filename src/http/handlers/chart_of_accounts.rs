// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Rekeningschema: the vereniging's accounts on their RGS codes, and the move
//! to a later RGS release that waits for the penningmeester (docs/ARCHITECTURE.md 4.8).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::Locale;
use crate::models::{Account, LedgerPolicy, RgsMove, RolePolicy, User, Vereniging, today};

/// Lists the accounts the chart shows, enabled or not, with the number length, and the proposed or confirmed move to a later RGS release.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let english = matches!(Locale::of(&request), Locale::En);
    let accounts: Vec<_> = Account::chart(vereniging, today()?)
        .await?
        .into_iter()
        .map(|account| {
            json!({
                "id": account.id,
                "number": account.number,
                "name": if english { &account.name_en } else { &account.name },
                "nameNl": account.name,
                "nameEn": account.name_en,
                "rgs": account.rgs_code,
                "rgsDescription": account.rgs_description,
                "kind": account.kind,
                "enabled": account.enabled,
                "vrijgesteld": account.vrijgesteld,
                "fitsSide": Account::fits_side(&account.number, &account.rgs_code),
            })
        })
        .collect();
    let rgs_move = match Account::rgs_move(vereniging).await? {
        Some(proposal) => proposal_props(proposal, english).await?,
        None => Value::Null,
    };

    Ok(inertia::render(
        "Settings/Rekeningschema",
        props! {
            accounts,
            rgsMove => rgs_move,
            numberLength => Vereniging::find_or_fail(vereniging).await?.account_number_length,
            // The bookable codes of the release, asked for only by the dialogs that pick one.
            rgsCodes => inertia::optional(async || Account::rgs_codes().await),
            canEdit => user.can(LedgerPolicy::configure, ()).await?,
        },
    ))
}

async fn proposal_props(proposal: RgsMove, english: bool) -> laravel::Result<Value> {
    let mut choices = Vec::with_capacity(proposal.choices.len());
    for choice in proposal.choices {
        let (name, name_en) = Account::find_or_fail(choice.id).await?.names().await?;
        let options = if choice.targets.is_empty() {
            Account::rubriek_codes(&proposal.version, &choice.rgs_code).await?
        } else {
            Account::rgs_described(&proposal.version, &choice.targets).await?
        };
        choices.push(json!({
            "id": choice.id,
            "number": choice.number,
            "name": if english { name_en } else { name },
            "rgs": choice.rgs_code,
            "options": options,
            "chosen": choice.chosen,
        }));
    }

    Ok(json!({ "version": proposal.version, "confirmed": proposal.confirmed, "choices": choices }))
}
