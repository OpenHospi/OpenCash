// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The choice of a vereniging for an e-mail address that has an account at more than one.

use laravel::inertia::{self, Inertia, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::http::handlers::sign_in::{self, ACCOUNTS};
use crate::models::{User, UserId, Vereniging, VerenigingId};

/// The vereniging the user picked.
#[laravel::input]
#[validate(anyone)]
pub struct Choice {
    #[validate(required.message("noAccount"))]
    vereniging: VerenigingId,
}

/// Shows the verenigingen of the address the sign-in screen took, or the screen again when it took
/// none.
pub async fn show(session: Session) -> laravel::Result<Response> {
    let Some(accounts) = session.get::<Vec<(VerenigingId, UserId)>>(ACCOUNTS) else {
        return Ok(redirect!(sign_in::show).into_response());
    };
    let mut verenigingen: Vec<Value> = Vec::with_capacity(accounts.len());
    for (id, _) in accounts {
        let vereniging = id.scope(async || Vereniging::find_or_fail(id).await).await?;
        verenigingen.push(json!({ "id": id, "name": vereniging.name }));
    }

    Ok(inertia::render("Auth/ChooseVereniging", props! { verenigingen => verenigingen }).into_response())
}

/// Goes on with the account at the vereniging the user picked, which must be one of the address.
pub async fn store(session: Session, inertia: Inertia, Valid(choice): Valid<Choice>) -> laravel::Result<Response> {
    let account = session
        .get::<Vec<(VerenigingId, UserId)>>(ACCOUNTS)
        .and_then(|accounts| accounts.into_iter().find(|(id, _)| *id == choice.vereniging));
    let Some((vereniging, user)) = account else {
        invalid!(vereniging => "noAccount");
    };
    let user = vereniging.scope(async || User::find_or_fail(user).await).await?;
    session.forget(ACCOUNTS);

    sign_in::route(&user, &session, &inertia).await
}
