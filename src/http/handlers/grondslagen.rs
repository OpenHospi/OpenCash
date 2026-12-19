// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The grondslagen of the toelichting of the jaarstukken, which the penningmeester may rewrite.

use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::models::{BoekjaarPolicy, User, Vereniging};

/// The text of the grondslagen; an empty one goes back to OpenCash's sentence.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct Grondslagen {
    #[validate(max_length(2000).message("grondslagenLength"))]
    text: Option<String>,
}

/// Stores the grondslagen of the vereniging.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Grondslagen>,
) -> laravel::Result<Redirect> {
    let text = input.text.as_deref().map(str::trim).filter(|text| !text.is_empty());
    Vereniging::set_grondslagen(&user, text).await?;

    Ok(Redirect::back())
}
