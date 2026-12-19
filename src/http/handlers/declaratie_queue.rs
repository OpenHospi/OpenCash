// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Beoordelen: the declaraties that wait for the penningmeester, for whoever reads them all.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use serde_json::json;

use super::declaraties::DECLARATIES;
use crate::http::handlers::{home, te_verwerken};
use crate::models::{Declaratie, LedgerPolicy, User};

/// Lists the waiting declaraties, the oldest first, with each one's receipt and IBAN.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let waiting = Declaratie::waiting(&user).await?;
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
        }));
    }

    Ok(inertia::render(
        "Declaraties/Beoordelen",
        props! {
            shell => home::shell(&user).await?,
            canBook => user.can(LedgerPolicy::configure, ()).await?,
            queue,
        },
    ))
}
