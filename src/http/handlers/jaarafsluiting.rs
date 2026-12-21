// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The year end of a boekjaar as one page: the checklist, the term of the jaarstukken, their
//! grondslagen and the closing (docs/ARCHITECTURE.md 4.9 and 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::reports::account_name;
use crate::http::handlers::reports::alv::grondslagen;
use crate::models::Locale;
use crate::models::{
    Boekjaar, BoekjaarId, BoekjaarPolicy, Boekjaren, Checklist, JaarstukkenTerm, Kasopname, LedgerPolicy,
    Resultaatbestemming, User, reserve_accounts,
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
            boekjaar => json!({
                "id": boekjaar.id,
                "label": boekjaar.label(),
                "end": boekjaar.ends_on,
                "state": boekjaar.state,
            }),
            checklist,
            kassen => kassen(boekjaar, Locale::of(&request)).await?,
            open,
            term => JaarstukkenTerm::of(boekjaar).await?,
            grondslagen => grondslagen(user.vereniging_id, Locale::of(&request)).await?,
            bestemming => bestemming(boekjaar, Locale::of(&request)).await?,
            canEdit => user.can(BoekjaarPolicy::manage, ()).await?,
        },
    ))
}

/// Each enabled kas with the date of its last count in the boekjaar, next to the tick of the
/// kasopname (#1057).
async fn kassen(boekjaar: &Boekjaar, locale: Locale) -> laravel::Result<Vec<Value>> {
    let counts = Kasopname::last_counts(boekjaar).await?;
    let mut kassen = Vec::new();
    for kas in Kasopname::kassen(boekjaar.vereniging_id).await? {
        let (nl, en) = kas.names().await?;
        let last = counts.iter().find(|(id, _)| *id == kas.id).map(|&(_, on)| on);
        kassen.push(json!({ "name": if matches!(locale, Locale::En) { en } else { nl }, "lastCount": last }));
    }

    Ok(kassen)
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
