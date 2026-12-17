// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The personal concepts of a booking (docs/ARCHITECTURE.md 4.12): only the author sees them.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::home;
use crate::models::{BookingKind, Concept, ConceptId, Draft, User};

/// Lists the concepts of the signed-in user, the last saved first.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let concepts = Concept::mine(&user).await?;
    let mut list = Vec::with_capacity(concepts.len());
    for concept in &concepts {
        let draft = concept.draft().await?;
        // A memoriaal has no one amount to show.
        let cents = match draft.kind {
            BookingKind::Memoriaal => None,
            BookingKind::Overboeking => draft.cents,
            BookingKind::Uit | BookingKind::In => Some(
                draft
                    .lines
                    .iter()
                    .try_fold(0_i64, |sum, line| sum.checked_add(line.cents.unwrap_or(0)))
                    .or_abort(500)?,
            ),
        };
        list.push(json!({
            "id": concept.id,
            "kind": draft.kind,
            "saved": concept.saved_at.in_tz("Europe/Amsterdam")?.date(),
            "date": draft.date,
            "description": draft.description,
            "cents": cents,
        }));
    }

    Ok(inertia::render(
        "Boekingen/Concepten",
        props! { shell => home::shell(&user).await?, concepts => list },
    ))
}

/// Saves the form as a new concept.
pub async fn store(Authenticated(user): Authenticated<User>, Valid(draft): Valid<Draft>) -> laravel::Result<Redirect> {
    Concept::save(&user, &draft).await?;

    Ok(redirect!(index))
}

/// Saves the form over an own concept.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<ConceptId>,
    Valid(draft): Valid<Draft>,
) -> laravel::Result<Redirect> {
    Concept::of(&user, id).await?.change(&draft).await?;

    Ok(redirect!(index))
}

/// Deletes an own concept.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<ConceptId>,
) -> laravel::Result<Redirect> {
    Concept::of(&user, id).await?.remove().await?;

    Ok(redirect!(index))
}
