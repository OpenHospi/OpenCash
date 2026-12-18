// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Boekjaren: every boekjaar with its state, and the next one the
//! penningmeester opens (docs/ARCHITECTURE.md 4.9 and 4.12).

use laravel::auth::{Authenticated, Authorizable};
use laravel::db::DatabaseError;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::home;
use crate::models::{Account, Boekjaar, BoekjaarPolicy, Length, RgsMove, RolePolicy, User, today};

/// The next boekjaar: twelve months, or a transition year to `ends_on` after the statuten change
/// on `statuten_on`.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct NextBoekjaar {
    ends_on: Option<Date>,
    #[validate(required_with(ends_on).message("statutenOn"))]
    statuten_on: Option<Date>,
}

/// Lists the boekjaren, the newest first, and the twelve months the next one would span.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let all = Boekjaar::query()
        .filter(Boekjaar::vereniging_id.eq(vereniging))
        .order_by(Boekjaar::starts_on.desc())
        .get()
        .await?;
    let next = match all.first() {
        Some(last) => {
            let from = last.ends_on.checked_add(1.day())?;
            Some(json!({ "from": from, "to": from.checked_add(12.months())?.checked_sub(1.day())? }))
        }
        None => None,
    };
    let rgs = Account::rgs_move(vereniging)
        .await?
        .and_then(|RgsMove { version, confirmed, .. }| confirmed.then_some(version));
    let today = today()?;
    let mut boekjaren = Vec::with_capacity(all.len());
    for boekjaar in &all {
        if boekjaar.in_app_on(today)? {
            boekjaren.push(json!({
                "id": boekjaar.id,
                "label": boekjaar.label(),
                "from": boekjaar.starts_on,
                "to": boekjaar.ends_on,
                "state": boekjaar.state,
                "alv": boekjaar.vastgesteld_on,
                "first": boekjaar.follows.is_none(),
            }));
        }
    }

    Ok(inertia::render(
        "Settings/Boekjaren",
        props! {
            shell => home::shell(&user).await?,
            boekjaren,
            next,
            rgs,
            canEdit => user.can(BoekjaarPolicy::manage, ()).await?,
        },
    ))
}

/// Opens the boekjaar after the last one.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NextBoekjaar>,
) -> laravel::Result<Redirect> {
    let length = match (input.ends_on, input.statuten_on) {
        (Some(ends_on), Some(statuten_on)) => Length::Until { ends_on, statuten_on },
        _ => Length::TwelveMonths,
    };
    match Boekjaar::open_next(&user, length).await {
        Ok(_) => Ok(Redirect::back()),
        // NOTE: the checks of `boekjaren` (BW 2:10a, and a boekjaar that ends with a month) refuse
        // only a transition year's last day; twelve months after a whole month always pass.
        Err(error) if refused_by_check(&error) => invalid!(ends_on => "boekjaarEnd"),
        Err(error) => Err(error),
    }
}

/// Tells whether `error` is a check of the table `boekjaren` refusing the row.
pub(crate) fn refused_by_check(error: &laravel::Error) -> bool {
    error
        .downcast_ref::<DatabaseError>()
        .and_then(DatabaseError::as_server_error)
        .and_then(|server| server.constraint.as_deref())
        .is_some_and(|constraint| constraint.starts_with("boekjaren_") && constraint.ends_with("_check"))
}
