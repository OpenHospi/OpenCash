// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The year end of a boekjaar as one page: the checklist, the term of the jaarstukken and the
//! closing (docs/ARCHITECTURE.md 4.9 and 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::home;
use crate::models::{BoekjaarId, BoekjaarPolicy, Boekjaren, Checklist, JaarstukkenTerm, LedgerPolicy, User};

/// Picks the boekjaar.
#[laravel::query]
pub struct JaarafsluitingQuery {
    boekjaar: Option<BoekjaarId>,
}

/// Shows the year end of the boekjaar to every role that reads the books; the penningmeester ticks
/// and closes.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<JaarafsluitingQuery>,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let boekjaar = boekjaren.shown();
    let checklist = Checklist::of(boekjaar).await?;
    let open = checklist.open();

    Ok(inertia::render(
        "Jaarafsluiting/Show",
        props! {
            shell => home::shell(&user).await?,
            boekjaren => boekjaren.props(),
            boekjaar => json!({
                "id": boekjaar.id,
                "label": boekjaar.label(),
                "end": boekjaar.ends_on,
                "state": boekjaar.state,
            }),
            checklist,
            open,
            term => JaarstukkenTerm::of(boekjaar).await?,
            canEdit => user.can(BoekjaarPolicy::manage, ()).await?,
        },
    ))
}
