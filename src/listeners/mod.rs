// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The listeners of the framework's events.

use laravel::auth::events::LoggedIn;
use laravel::event::{Event, listener};
use laravel::model::update;

use crate::models::{User, Vereniging, today};

/// Records the day a role holder signs in, which ends a dormancy; a member without a role counts
/// for nothing, nor does traffic of an integration.
///
/// # Errors
///
/// Returns the database's error, which refuses the sign-in.
// NOTE: laravel-rust 0.4 authentication.md, "Events": `login` dispatches `LoggedIn`; the listener
// runs at dispatch, inside the sign-in's own transaction.
#[listener(at_dispatch)]
pub async fn note_role_sign_in(event: Event<LoggedIn<User>>) -> laravel::Result<()> {
    let user = &event.user;
    let vereniging = user.vereniging_id;
    vereniging
        .scope(async || {
            if user.role().await?.is_none() {
                return Ok(());
            }
            let today = today()?;
            update!(Vereniging::query().filter(Vereniging::id.eq(vereniging)) {
                role_signed_in_on: today,
            })
            .await
            .map(drop)
        })
        .await
}
