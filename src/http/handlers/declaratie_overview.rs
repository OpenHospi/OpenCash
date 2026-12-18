// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Alle declaraties: every declaratie of a boekjaar, for whoever reads them all.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use super::declaraties::DECLARATIES;
use crate::http::handlers::{home, te_verwerken};
use crate::models::{BoekjaarId, Boekjaren, Declaratie, DeclaratieStatus, User};

/// Picks the boekjaar, by the date of the expense, and optionally one status.
#[laravel::query]
pub struct OverviewQuery {
    boekjaar: Option<BoekjaarId>,
    status: Option<DeclaratieStatus>,
}

/// Lists every declaratie of the boekjaar with its submitter, amount, IBAN and status.
// NOTE: BW 2:48 lid 2: the kascommissie checks the decided declaraties as well as the waiting ones.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<OverviewQuery>,
) -> laravel::Result<Page> {
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let found = Declaratie::of_boekjaar(&user, boekjaren.shown(), query.status).await?;
    let mut names = HashMap::new();
    let mut declaraties = Vec::with_capacity(found.len());
    for declaratie in found {
        if let Entry::Vacant(slot) = names.entry(declaratie.submitted_by) {
            let submitter = User::query()
                .filter(User::vereniging_id.eq(user.vereniging_id) & User::id.eq(declaratie.submitted_by))
                .first_or_fail()
                .await?;
            slot.insert(submitter.person().await?.name);
        }
        declaraties.push(json!({
            "id": declaratie.id,
            "href": format!("{DECLARATIES}/{}", declaratie.id),
            "date": declaratie.spent_on,
            "person": names.get(&declaratie.submitted_by),
            "description": declaratie.decrypt_description().await?,
            "cents": declaratie.cents,
            "iban": declaratie.payee().await?.map(|payee| te_verwerken::grouped(&payee.iban)),
            "status": declaratie.status,
        }));
    }

    Ok(inertia::render(
        "Declaraties/Alle",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            status => query.status,
            declaraties,
        },
    ))
}
