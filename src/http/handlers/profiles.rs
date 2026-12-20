// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Mijn account, Profiel: the person's own name and e-mail address.

use laravel::auth::Authenticated;
use laravel::container::Inject;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::email_changes::{self, Ceremony};
use crate::http::handlers::issuer_sign_in;
use crate::models::{Issuer, Passkey, User};

/// The name the user gives.
#[laravel::input]
#[validate(authenticated)]
pub struct Rename {
    #[validate(required.message("name"), max_length(200).message("name"))]
    name: String,
}

/// Shows the user's name and e-mail address, the address that waits for its link, and what a new
/// address asks first: a fresh passkey sign-in with the challenge, or one at the vereniging's
/// issuer for a user without a passkey. A synced member changes nothing here.
pub async fn index(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    let person = user.person().await?;
    let synced = user.synced().await?;
    let held: Vec<_> = Passkey::of(&user)
        .await?
        .into_iter()
        .map(|(_, credential)| credential)
        .collect();
    let confirm = if synced || held.is_empty() {
        None
    } else {
        let (options, confirm) = Passkey::start_confirming(&webauthn, &held)?;
        Ceremony::put(&session, confirm);
        Some(options)
    };
    let issuer = !synced
        && held.is_empty()
        && user.issuer_subject_index.is_some()
        && Issuer::of(user.vereniging_id).await?.is_some();
    let reauthenticated = issuer && issuer_sign_in::holds_reauthentication(&session, user.id, email_changes::FRESH);

    Ok(inertia::render(
        "Account/Profiel",
        props! {
            name => person.name,
            email => person.email,
            pendingEmail => user.decrypt_pending_email().await?,
            synced => synced,
            confirm => confirm,
            issuer => issuer,
            reauthenticated => reauthenticated,
        },
    ))
}

/// Changes the user's own name; a synced member gets a `403`.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    inertia: Inertia,
    Valid(input): Valid<Rename>,
) -> laravel::Result<Redirect> {
    if user.rename(input.name.trim()).await? {
        inertia.flash("renamed", true);
    }

    Ok(redirect!(index))
}
