// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The code that confirms the applicant's address. It confirms the address only and signs nobody
//! in (ASVS 5.0 6.3.6).

use laravel::config::Section;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use super::{Page, TAKEOVER, reached, redirect_to};
use crate::config::signup::SignupLimits;
use crate::http::handlers::language::Locale;
use crate::http::handlers::signup::code::props_of;
use crate::http::handlers::signup::send_code;
use crate::models::{CODE_ATTEMPTS, CodeCheck};

/// The code from the e-mail.
#[laravel::input]
#[validate(anyone)]
pub struct TypedCode {
    #[validate(required.message("signupCode"), max_length(16).message("signupCode"))]
    code: String,
}

/// Shows the field for the code, with the attempts left and the wait before a new code.
pub async fn show(session: Session) -> Response {
    match reached(&session, Page::Code) {
        Ok(taking) if taking.confirmed => redirect_to(Page::Extract).into_response(),
        Ok(taking) => inertia::render(
            "Auth/Takeover",
            props! { page => "code", email => taking.applicant.email, code => props_of(&taking.code) },
        )
        .into_response(),
        Err(redirect) => redirect.into_response(),
    }
}

/// Checks the code: a match confirms the address and goes on to the extract; a wrong one takes an
/// attempt.
pub async fn store(session: Session, Valid(input): Valid<TypedCode>) -> laravel::Result<Redirect> {
    let mut taking = match reached(&session, Page::Code) {
        Ok(taking) => taking,
        Err(redirect) => return Ok(redirect),
    };
    if taking.confirmed {
        return Ok(redirect_to(Page::Extract));
    }
    match taking.code.clone().check(&input.code) {
        CodeCheck::Confirmed => {
            taking.confirmed = true;
            // NOTE: docs/ARCHITECTURE.md 4.4: a code is used once.
            taking.code.attempts = CODE_ATTEMPTS;
            session.put(TAKEOVER, taking);
            Ok(redirect_to(Page::Extract))
        }
        CodeCheck::Wrong(code) => {
            let left = CODE_ATTEMPTS - code.attempts;
            taking.code = code;
            session.put(TAKEOVER, taking);
            invalid!(code => format!("signupCodeWrong|{left}"));
        }
        CodeCheck::Expired => invalid!(code => "signupCodeExpired"),
        CodeCheck::Blocked => {
            taking.code.attempts = CODE_ATTEMPTS;
            session.put(TAKEOVER, taking);
            invalid!(code => "signupCodeBlocked");
        }
    }
}

/// E-mails a new code, which replaces the last one, once the wait after the last one passed.
pub async fn update(session: Session, limits: Section<SignupLimits>) -> laravel::Result<Redirect> {
    let mut taking = match reached(&session, Page::Code) {
        Ok(taking) => taking,
        Err(redirect) => return Ok(redirect),
    };
    if taking.confirmed {
        return Ok(redirect_to(Page::Extract));
    }
    if taking.code.wait() > 0 {
        invalid!(code => "signupCodeWait");
    }
    let locale = session.get::<Locale>("locale").unwrap_or_default();
    taking.code = send_code(&taking.applicant.email, locale, &limits).await?;
    session.put(TAKEOVER, taking);

    Ok(redirect_to(Page::Code))
}
