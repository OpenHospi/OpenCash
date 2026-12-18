// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The optional omzetbelastingnummer of the vereniging.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::fiscal_status;
use crate::models::{BoekjaarPolicy, Omzetbelastingnummer as Rule, User, Vereniging};

/// The omzetbelastingnummer, or none to remove it.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct Omzetbelastingnummer {
    #[validate(Rule)]
    omzetbelastingnummer: Option<String>,
}

/// Sets or removes the omzetbelastingnummer.
pub async fn update(
    Authenticated(actor): Authenticated<User>,
    Valid(input): Valid<Omzetbelastingnummer>,
) -> laravel::Result<Redirect> {
    Vereniging::set_omzetbelastingnummer(&actor, input.omzetbelastingnummer.as_deref()).await?;

    Ok(redirect!(fiscal_status::show))
}
