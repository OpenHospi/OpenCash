// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The code that confirms the applicant's address. It confirms the address only and signs nobody
//! in (ASVS 5.0 6.3.6).

use laravel::config::Section;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use super::{Page, SIGNUP, reached, redirect_to, send_code};
use crate::config::signup::SignupLimits;
use crate::http::handlers::language::Locale;
use crate::models::{CODE_ATTEMPTS, CodeCheck, SignupCode};

/// The code from the e-mail.
#[laravel::input]
#[validate(anyone)]
pub struct TypedCode {
    #[validate(required.message("signupCode"), max_length(16).message("signupCode"))]
    code: String,
}

/// Shows the field for the code, with the attempts left and the wait before a new code.
pub async fn show(session: Session) -> laravel::Result<Response> {
    let applying = match reached(&session, Page::Code) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect.into_response()),
    };
    let Some(account) = applying.account else {
        return Ok(redirect_to(Page::Account).into_response());
    };

    Ok(inertia::render(
        "Auth/Signup",
        props! {
            page => "code",
            step => Page::Code.step(),
            email => account.applicant.email,
            code => props_of(&account.code),
        },
    )
    .into_response())
}

/// Checks the code: a match confirms the address and goes on to the passkey; a wrong one takes an
/// attempt.
pub async fn store(session: Session, Valid(input): Valid<TypedCode>) -> laravel::Result<Redirect> {
    let mut applying = match reached(&session, Page::Code) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect),
    };
    let Some(account) = applying.account.as_mut() else {
        return Ok(redirect_to(Page::Account));
    };
    if account.confirmed {
        return Ok(redirect_to(Page::Passkey));
    }
    match account.code.clone().check(&input.code) {
        CodeCheck::Confirmed => {
            account.confirmed = true;
            // NOTE: docs/ARCHITECTURE.md 4.4: a code is used once.
            account.code.attempts = CODE_ATTEMPTS;
            session.put(SIGNUP, applying);
            Ok(redirect_to(Page::Passkey))
        }
        CodeCheck::Wrong(code) => {
            let left = CODE_ATTEMPTS - code.attempts;
            account.code = code;
            session.put(SIGNUP, applying);
            invalid!(code => format!("signupCodeWrong|{left}"));
        }
        CodeCheck::Expired => invalid!(code => "signupCodeExpired"),
        CodeCheck::Blocked => {
            account.code.attempts = CODE_ATTEMPTS;
            session.put(SIGNUP, applying);
            invalid!(code => "signupCodeBlocked");
        }
    }
}

/// E-mails a new code, which replaces the last one, once the wait after the last one passed.
pub async fn update(session: Session, limits: Section<SignupLimits>) -> laravel::Result<Redirect> {
    let mut applying = match reached(&session, Page::Code) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect),
    };
    let Some(account) = applying.account.as_mut() else {
        return Ok(redirect_to(Page::Account));
    };
    if account.confirmed {
        return Ok(redirect_to(Page::Passkey));
    }
    if account.code.wait() > 0 {
        invalid!(code => "signupCodeWait");
    }
    let locale = session.get::<Locale>("locale").unwrap_or_default();
    account.code = send_code(&account.applicant.email, locale, &limits).await?;
    session.put(SIGNUP, applying);

    Ok(redirect_to(Page::Code))
}

/// Returns what the code page shows of `code`: the attempts left, whether it expired and the wait
/// before a new one.
pub(crate) fn props_of(code: &SignupCode) -> serde_json::Value {
    serde_json::json!({
        "attemptsLeft": CODE_ATTEMPTS.saturating_sub(code.attempts),
        "expired": matches!(code.over(), Some(CodeCheck::Expired)),
        "resendIn": code.wait(),
    })
}
