// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The first step: the vereniging found by its KvK number.

use laravel::config::Section;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};

use super::{Applying, Found, Page, SIGNUP, in_use, redirect_to, refuse_past_the_limits};
use crate::config::signup::SignupLimits;
use crate::kvk::{Bedrijfsdata, KvkNumber, KvkProvider};
use crate::models::Signup;

/// The KvK number the applicant looks up.
#[laravel::input]
#[validate(anyone)]
pub struct Lookup {
    #[validate(required.message("kvk"), digits(8).message("kvk"))]
    kvk: String,
}

/// Shows the KvK field, filled from a signup in progress.
pub async fn show(session: Session) -> laravel::Result<InertiaPage> {
    let kvk = session
        .get::<Applying>(SIGNUP)
        .and_then(|applying| applying.found)
        .map(|found| found.number);

    Ok(inertia::render(
        "Auth/Signup",
        props! { page => "kvk", step => Page::Kvk.step(), kvk => kvk },
    ))
}

/// Looks the number up and starts the signup with what the KvK source said. A number another
/// administration holds goes to the page that says so, and nothing is made.
// NOTE: #573 (owner, 2026-12-18): a vereniging that uses OpenCash already gets an invitation from
// its penningmeester; one administration per KvK number (docs/ARCHITECTURE.md 4.3).
pub async fn store(
    session: Session,
    limits: Section<SignupLimits>,
    input: ValidRequest<Lookup>,
) -> laravel::Result<Redirect> {
    let (input, request) = input.into_parts();
    refuse_past_the_limits(&request, &limits).await?;
    let Ok(number) = KvkNumber::try_from(input.kvk) else {
        invalid!(kvk => "kvk");
    };
    if Signup::kvk_number_in_use(&number).await? {
        session.forget(SIGNUP);
        return Ok(redirect!(in_use::show));
    }
    let answer = Bedrijfsdata.lookup(&number).await;
    session.put(SIGNUP, Applying::start(Some(Found { number, answer })));

    Ok(redirect_to(Page::Vereniging))
}
