// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Beoordelen: the declaraties that wait for the penningmeester, for whoever reads them all.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::declaraties::{self, DECLARATIES};
use crate::http::handlers::te_verwerken;
use crate::models::{Declaratie, LedgerPolicy, Locale, User};

/// Lists the waiting declaraties, the oldest first, with each one's receipt and IBAN, and for the
/// penningmeester what the review of each one chooses from.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    let waiting = Declaratie::waiting(&user).await?;
    let can_book = user.can(LedgerPolicy::configure, ()).await?;
    let mut queue = Vec::with_capacity(waiting.len());
    for declaratie in waiting {
        let submitter = User::query()
            .filter(User::vereniging_id.eq(user.vereniging_id) & User::id.eq(declaratie.submitted_by))
            .first_or_fail()
            .await?;
        let receipt = declaratie.receipt().await?;
        queue.push(json!({
            "id": declaratie.id,
            "href": format!("{DECLARATIES}/{}", declaratie.id),
            "date": declaratie.spent_on,
            "person": submitter.person().await?.name,
            "description": declaratie.decrypt_description().await?,
            "cents": declaratie.cents,
            "iban": declaratie.payee().await?.map(|payee| te_verwerken::grouped(&payee.iban)),
            "newIban": declaratie.new_iban,
            "late": declaratie.late_reason.is_some(),
            "own": declaratie.submitted_by == user.id,
            "receipt": receipt.map(|_| format!("{DECLARATIES}/{}/bon/1", declaratie.id)),
            "assessment": if can_book && declaratie.submitted_by != user.id {
                declaraties::assessment(&declaratie).await?
            } else {
                Value::Null
            },
        }));
    }

    Ok(inertia::render(
        "Declaraties/Beoordelen",
        props! {
            choices => if can_book {
                declaraties::choices(user.vereniging_id, matches!(Locale::of(&request), Locale::En)).await?
            } else {
                Value::Null
            },
            queue,
        },
    ))
}
