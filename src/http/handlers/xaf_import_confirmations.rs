// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's confirmation of the mapping of a switch, which posts the beginbalans and
//! keeps the history (docs/ARCHITECTURE.md 4.12).

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::beginbalans;
use crate::http::handlers::language::Locale;
use crate::models::beginbalans::first_boekjaar;
use crate::models::xaf_switch::Confirmation;
use crate::models::{User, XafSwitch};

/// Maps every account and code of the files and posts the beginbalans of the first boekjaar.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(confirmation): Valid<Confirmation>,
) -> laravel::Result<Redirect> {
    let word = match session.get("locale").unwrap_or_default() {
        Locale::En => "Opening balance",
        Locale::Nl => "Beginbalans",
    };
    let label = first_boekjaar(user.vereniging_id).await?.label();
    XafSwitch::confirm(&user, confirmation, format!("{word} {label}")).await?;

    Ok(redirect!(beginbalans::show))
}
