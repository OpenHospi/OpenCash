// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::auth::Authenticated;
use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::http::handlers::home;
use crate::models::{User, Vereniging};

pub(crate) const RECOVERY_CODES: &str = "recovery_codes";

/// Shows the recovery codes of a new passkey, once, with the vereniging's name for the saved file.
pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Response> {
    let Some(codes) = session.pull::<Vec<String>>(RECOVERY_CODES) else {
        return Ok(redirect!(home::show).into_response());
    };
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;

    Ok(inertia::render(
        "Auth/RecoveryCodes",
        props! { codes => codes, vereniging => vereniging.name },
    )
    .into_response())
}
