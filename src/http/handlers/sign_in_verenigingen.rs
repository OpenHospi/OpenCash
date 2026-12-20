// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! "Inloggen via je vereniging": the verenigingen with an issuer, and the pick of one.

use laravel::cookie::Cookie;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::issuer_sign_in;
use crate::models::{ListedVereniging, VerenigingId};

/// The first-party cookie that keeps the vereniging this browser last signed in to.
pub const VERENIGING_COOKIE: &str = "opencash_vereniging";

/// The vereniging the visitor picked.
#[laravel::input]
#[validate(anyone)]
pub struct Pick {
    #[validate(required.message("required"))]
    vereniging: VerenigingId,
}

/// Lists the approved verenigingen that sign in through an issuer, by name and plaats.
// NOTE: owner, 2026-12-19 (#812): a vereniging is a legal person in the public KvK register, so the
// list names no person, and it is the same for every visitor.
pub async fn index() -> laravel::Result<Json<Vec<ListedVereniging>>> {
    Ok(Json(ListedVereniging::all().await?))
}

/// Sends the browser to the issuer of the vereniging the visitor picked, and remembers the pick.
// NOTE: ASVS 5.0 6.3.8 and 6.8.1: the issuer comes from the pick, never from the e-mail address, so
// no response tells which vereniging an address belongs to.
pub async fn store(session: Session, inertia: Inertia, Valid(pick): Valid<Pick>) -> laravel::Result<Response> {
    if ListedVereniging::find(pick.vereniging).await?.is_none() {
        invalid!(vereniging => "unknownVereniging");
    }
    let Some(leave) = issuer_sign_in::leave(pick.vereniging, false, &session, &inertia).await? else {
        invalid!(vereniging => "unknownVereniging");
    };

    Ok(leave.into_response().with_cookie(remember(pick.vereniging)))
}

/// Returns the cookie that remembers the vereniging this browser signed in to, so its sign-in
/// page offers it first. It holds the id alone, encrypted, HttpOnly and SameSite=Lax by the session
/// configuration.
pub(crate) fn remember(vereniging: VerenigingId) -> Cookie {
    Cookie::new(VERENIGING_COOKIE, vereniging.to_string()).forever()
}

/// Returns the vereniging the browser's cookie remembers while it is still listed.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn remembered(request: &Request) -> laravel::Result<Option<ListedVereniging>> {
    let Some(id) = request
        .cookie(VERENIGING_COOKIE)
        .and_then(|value| value.parse::<i64>().ok())
    else {
        return Ok(None);
    };

    ListedVereniging::find(VerenigingId::from(id)).await
}
