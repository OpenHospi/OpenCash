// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Which Congressus members the member sync reads, and whether they sign in without a role (#995).

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::integrations;
use crate::integrations::Integration;
use crate::models::{CongressusKey, IntegrationPolicy, User};

/// The member statuses to read, none for the default, and the switch "Leden mogen inloggen en
/// declaraties indienen".
#[laravel::input]
#[validate(authorize(IntegrationPolicy::connect))]
pub struct Members {
    /// Absent for every status that is neither archived nor deceased.
    #[validate(min_items(1).message("statuses"), max_items(200).message("statuses"))]
    statuses: Option<Vec<i64>>,
    #[serde(default)]
    sign_in: bool,
}

/// Stores the choice and queues a member sync; switching sign-in off ends the members' sessions.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Members>,
) -> laravel::Result<Redirect> {
    CongressusKey::set_members(&user, input.statuses, input.sign_in).await?;

    Ok(redirect!(integrations::show, Integration::Congressus.slug()))
}
