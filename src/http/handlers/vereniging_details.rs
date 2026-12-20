// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Vereniging: the name and the general e-mail address the bestuur changes, and
//! the KvK number, which the bestuur asks for once and the OpenCash team approves.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::kvk_number_lookups::{LOOKED_UP, LookedUp};
use crate::models::{KvkNumberRequest, KvkNumberRequestPolicy, RolePolicy, User, Vereniging, VerenigingPolicy};

#[laravel::input]
#[validate(authorize(VerenigingPolicy::update))]
pub struct Details {
    #[validate(required.message("name"), max_length(200).message("name"))]
    name: String,
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    notices: String,
}

/// Shows the vereniging's details to every role that sees its settings, editable by the bestuur.
pub async fn index(session: Session, Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let can_ask = user.can(KvkNumberRequestPolicy::create, ()).await?;
    let looked_up = can_ask
        .then(|| session.get::<LookedUp>(LOOKED_UP))
        .flatten()
        .map(|looked_up| {
            json!({
                "number": looked_up.number,
                "check": looked_up.answer.check,
                "name": looked_up.answer.name,
                "city": looked_up.answer.city,
            })
        });
    let asked = match vereniging.kvk_number {
        Some(_) => None,
        None => KvkNumberRequest::open(user.vereniging_id)
            .await?
            .map(|request| json!({ "number": request.kvk_number })),
    };
    let rejected = match vereniging.kvk_number {
        Some(_) => None,
        None => KvkNumberRequest::last_rejected(user.vereniging_id)
            .await?
            .map(|request| json!({ "number": request.kvk_number, "reason": request.reason })),
    };

    Ok(inertia::render(
        "Settings/Vereniging",
        props! {
            name => vereniging.name.clone(),
            kvk => vereniging.kvk_number.clone(),
            notices => vereniging.decrypt_role_address().await?,
            canEdit => user.can(VerenigingPolicy::update, ()).await?,
            canAskKvk => can_ask,
            kvkLookedUp => looked_up,
            kvkAsked => asked,
            kvkRejected => rejected,
        },
    ))
}

/// Changes the name and the general e-mail address; every bestuurslid hears of it.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    Valid(input): Valid<Details>,
) -> laravel::Result<Redirect> {
    if Vereniging::change_details(&user, input.name.trim(), input.notices.trim()).await? {
        inertia.flash("changed", true);
    }

    Ok(redirect!(index))
}
