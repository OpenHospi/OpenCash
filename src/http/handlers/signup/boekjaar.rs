// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The start of the vereniging's boekjaar and the address of its bestuur.

use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;

use super::{SIGNUP, Step, Year, reached, redirect_to};

/// The boekjaar and the role address.
// NOTE: docs/ARCHITECTURE.md 4.3 and 4.9: the signup asks the start of the boekjaar, with no
// default, and a role address such as `bestuur@` for the notices about retention and inactivity.
#[laravel::input]
#[validate(anyone)]
pub struct Boekjaar {
    #[validate(required.message("yearStart"), date.message("yearStart"))]
    year_start: Date,
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    role_address: String,
}

/// Shows the fields of the boekjaar and the role address, filled from the signup.
pub async fn show(session: Session) -> laravel::Result<Response> {
    let applying = match reached(&session, Step::Boekjaar) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect.into_response()),
    };

    Ok(inertia::render(
        "Auth/Signup",
        props! { step => Step::Boekjaar as u8, year => applying.year },
    )
    .into_response())
}

/// Keeps the boekjaar and the role address in the signup and goes on to the passkey.
pub async fn store(session: Session, Valid(input): Valid<Boekjaar>) -> laravel::Result<Redirect> {
    let mut applying = match reached(&session, Step::Boekjaar) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect),
    };
    applying.year = Some(Year {
        start: input.year_start,
        role_address: input.role_address,
    });
    session.put(SIGNUP, applying);

    Ok(redirect_to(Step::Passkey))
}
