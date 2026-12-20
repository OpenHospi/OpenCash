// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The bestuur asks the OpenCash team for the KvK number it looked up.

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::kvk_number_lookups::{LOOKED_UP, LookedUp};
use crate::http::handlers::vereniging_details;
use crate::models::{KvkNumberRefusal, KvkNumberRequest, KvkNumberRequestPolicy, User};

/// Asks the team for the looked-up number; the number takes effect when the team approves it.
pub async fn store(
    session: Session,
    inertia: Inertia,
    Authenticated(user): Authenticated<User>,
) -> laravel::Result<Redirect> {
    user.authorize(KvkNumberRequestPolicy::create, ()).await?;
    let Some(looked_up) = session.get::<LookedUp>(LOOKED_UP) else {
        invalid!(kvk => "kvk");
    };
    if let Err(error) = KvkNumberRequest::ask(&user, &looked_up.number, &looked_up.answer).await {
        let Some(refusal) = error.downcast_ref::<KvkNumberRefusal>() else {
            return Err(error);
        };
        invalid!(kvk => refusal.message());
    }
    session.forget(LOOKED_UP);
    inertia.flash("kvkRequested", true);

    Ok(redirect!(vereniging_details::index))
}
