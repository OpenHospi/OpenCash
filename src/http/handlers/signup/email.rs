// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The first step of a signup: the applicant's name and e-mail address, which get a code.

use laravel::config::Section;
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;

use super::{Applying, SIGNUP, Step, address_key, code};
use crate::config::signup::SignupLimits;
use crate::http::handlers::language::Locale;
use crate::http::middleware::network;
use crate::models::{Person, SignupCode};

/// The applicant.
#[laravel::input]
#[validate(anyone)]
pub struct Applicant {
    #[validate(required.message("name"), max_length(200).message("name"))]
    name: String,
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    email: String,
}

/// Shows the fields for the applicant's name and address, filled from a signup in progress.
pub async fn show(session: Session) -> laravel::Result<Page> {
    let applicant = session.get::<Applying>(SIGNUP).map(|applying| applying.applicant);

    Ok(inertia::render(
        "Auth/Signup",
        props! { step => Step::Email as u8, applicant => applicant },
    ))
}

/// Starts a signup and e-mails its code, unless the address asked too many codes this hour or the
/// signup limits are reached already.
pub async fn store(
    session: Session,
    limits: Section<SignupLimits>,
    input: ValidRequest<Applicant>,
) -> laravel::Result<Redirect> {
    let (input, request) = input.into_parts();
    refuse_past_the_limits(&request, &limits).await?;
    let locale = session.get::<Locale>("locale").unwrap_or_default();
    let code = send_code(&input.email, locale, &limits).await?;
    session.put(
        SIGNUP,
        Applying {
            applicant: Person {
                name: input.name,
                email: input.email,
            },
            code,
            confirmed: false,
            vereniging: None,
            year: None,
            enrolment: None,
        },
    );

    Ok(redirect!(code::show))
}

/// Counts a code for `email` and e-mails it.
pub(crate) async fn send_code(email: &str, locale: Locale, limits: &SignupLimits) -> laravel::Result<SignupCode> {
    rate_limit::attempt(
        &format!("signup-codes|address:{}", address_key(email)),
        Limit::per_hour(limits.codes_per_hour),
    )
    .await??;
    let (code, mail) = SignupCode::issue(locale)?;
    // NOTE: laravel-rust 0.4 mail.md, "Queueing mail": a queued mail is encrypted with the
    // application key, so the code is no plaintext in the queue.
    mail::to(email).queue(mail).await?;

    Ok(code)
}

/// The keys and limits of new administrations: per client network in 24 hours, and in total per day.
pub(crate) fn founding_limits(request: &Request, limits: &SignupLimits) -> [(String, Limit); 2] {
    [
        (
            format!("signups|address:{}", network(request.ip())),
            Limit::per_day(limits.per_address),
        ),
        ("signups|all".to_owned(), Limit::per_day(limits.per_day)),
    ]
}

/// Refuses with a `429` when a signup could not found its administration anyway.
async fn refuse_past_the_limits(request: &Request, limits: &SignupLimits) -> laravel::Result<()> {
    for (key, limit) in founding_limits(request, limits) {
        rate_limit::check(&key, limit).await??;
    }

    Ok(())
}
