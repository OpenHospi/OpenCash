// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::inertia::{self, props};
use laravel::prelude::*;

use crate::http::handlers::home;

pub(crate) const RECOVERY_CODES: &str = "recovery_codes";

/// Shows the recovery codes of a new passkey, once.
pub async fn show(session: Session) -> Response {
    match session.pull::<Vec<String>>(RECOVERY_CODES) {
        Some(codes) => inertia::render("Auth/RecoveryCodes", props! { codes => codes }).into_response(),
        None => redirect!(home::show).into_response(),
    }
}
