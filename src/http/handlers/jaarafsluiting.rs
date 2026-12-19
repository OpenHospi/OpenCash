// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The year end of a boekjaar as one page: the checklist, the term of the jaarstukken, their
//! grondslagen and the closing (docs/ARCHITECTURE.md 4.9 and 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::jaarstukken::grondslagen;
use crate::http::handlers::reports::account_name;
use crate::models::Locale;
use crate::models::{
    Boekjaar, BoekjaarId, BoekjaarPolicy, Boekjaren, Checklist, JaarstukkenTerm, LedgerPolicy, Resultaatbestemming,
    User, reserve_accounts,
};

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
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(LedgerPolicy::view, ()).await?;
    let boekjaren = Boekjaren::of(user.vereniging_id, query.boekjaar).await?;
    let boekjaar = boekjaren.shown();
    let checklist = Checklist::of(boekjaar).await?;
    let open = checklist.open();

    Ok(inertia::render(
        "Jaarafsluiting/Show",
        props! {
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
            grondslagen => grondslagen(user.vereniging_id, Locale::of(&request)).await?,
            bestemming => bestemming(boekjaar, Locale::of(&request)).await?,
            canEdit => user.can(BoekjaarPolicy::manage, ()).await?,
        },
    ))
}

/// The resultaatbestemming of the boekjaar: OpenCash's proposal per bestemmingsreserve with its
/// name, the reserve that takes the rest, and the entry once it is booked.
async fn bestemming(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Value> {
    let proposal = Resultaatbestemming::propose(boekjaar).await?;
    let reserves = reserve_accounts(boekjaar.vereniging_id).await?;
    let name = |id| {
        reserves.iter().find(|reserve| reserve.id == id).map(|reserve| {
            format!(
                "{} {}",
                reserve.number,
                account_name(locale, &reserve.name, &reserve.name_en)
            )
        })
    };

    Ok(json!({
        "result": proposal.result,
        "lines": proposal.lines.iter().map(|line| json!({
            "account": line.account,
            "name": name(line.account),
            "added": line.added,
            "withdrawn": line.withdrawn,
        })).collect::<Vec<_>>(),
        "restTo": proposal.rest_to.and_then(name),
        "entry": proposal.entry,
    }))
}
