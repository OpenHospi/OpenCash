// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vereniging a signup founds: its name, its KvK number or a description and a public link
//! without one, its city, and the applicant's place in the bestuur.

use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use super::{SIGNUP, Step, reached, redirect_to};
use crate::kvk::KvkNumber;
use crate::models::{BoardRole, SignupVereniging};

/// The vereniging, as the applicant describes it.
// NOTE: docs/ARCHITECTURE.md 4.3: a vereniging without KvK registration may sign up with a short
// description and one public link; a number that is entered is always checked.
#[laravel::input]
#[validate(anyone)]
pub struct Vereniging {
    #[validate(required.message("name"), max_length(200).message("name"))]
    name: String,
    no_kvk: bool,
    #[validate(required_if_declined(no_kvk).message("kvk"), prohibited_if_accepted(no_kvk), digits(8).message("kvk"))]
    kvk: Option<String>,
    #[validate(required_if_accepted(no_kvk).message("about"), prohibited_if_declined(no_kvk), max_length(500).message("about"))]
    about: Option<String>,
    #[validate(required_if_accepted(no_kvk).message("link"), prohibited_if_declined(no_kvk), url("https").message("link"), max_length(500).message("link"))]
    link: Option<String>,
    #[validate(required.message("city"), max_length(100).message("city"))]
    city: String,
    #[validate(required.message("boardRole"))]
    board_role: BoardRole,
}

/// Shows the fields of the vereniging, filled from the signup.
pub async fn show(session: Session) -> laravel::Result<Response> {
    let applying = match reached(&session, Step::Vereniging) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect.into_response()),
    };

    Ok(inertia::render(
        "Auth/Signup",
        props! { step => Step::Vereniging as u8, vereniging => applying.vereniging },
    )
    .into_response())
}

/// Keeps the vereniging in the signup and goes on to the boekjaar.
pub async fn store(session: Session, Valid(input): Valid<Vereniging>) -> laravel::Result<Redirect> {
    let mut applying = match reached(&session, Step::Vereniging) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect),
    };
    let kvk_number = match input.kvk.map(KvkNumber::try_from) {
        Some(Ok(number)) => Some(number),
        Some(Err(_)) => invalid!(kvk => "kvk"),
        None => None,
    };
    applying.vereniging = Some(SignupVereniging {
        name: input.name,
        kvk_number,
        about: input.about,
        link: input.link,
        city: input.city,
        board_role: input.board_role,
    });
    // A changed vereniging asks for the boekjaar step again, so the passkey founds what was shown.
    applying.enrolment = None;
    session.put(SIGNUP, applying);

    Ok(redirect_to(Step::Boekjaar))
}
