// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The third step: the applicant's name, e-mail address and place in the bestuur, which get a code.

use laravel::config::Section;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::{ValidRequest, invalid};
use serde_json::json;

use super::{Account, Page, SIGNUP, reached, redirect_to, refuse_past_the_limits, send_code};
use crate::config::signup::SignupLimits;
use crate::http::handlers::language::Locale;
use crate::models::{BoardRole, Person, agreement};

/// The applicant.
#[laravel::input]
#[validate(anyone)]
pub struct Applicant {
    #[validate(required.message("name"), max_length(200).message("name"))]
    name: String,
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    email: String,
    #[validate(required.message("boardRole"))]
    board_role: BoardRole,
    /// The applicant declares the authority to represent the vereniging and accepts the
    /// verwerkersovereenkomst and the gebruiksvoorwaarden for it.
    #[serde(default)]
    accepted: bool,
}

/// Shows the fields of the applicant, filled from the signup.
pub async fn show(session: Session) -> laravel::Result<Response> {
    let applying = match reached(&session, Page::Account) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect.into_response()),
    };
    let account = applying.account.map(|account| {
        json!({ "name": account.applicant.name, "email": account.applicant.email, "board_role": account.board_role })
    });

    Ok(inertia::render(
        "Auth/Signup",
        props! {
            page => "account",
            step => Page::Account.step(),
            account => account,
            accepting => agreement::required(),
        },
    )
    .into_response())
}

/// Keeps the applicant and e-mails the code, unless the address asked too many codes this hour or
/// the signup limits are reached already.
pub async fn store(
    session: Session,
    limits: Section<SignupLimits>,
    input: ValidRequest<Applicant>,
) -> laravel::Result<Redirect> {
    let (input, request) = input.into_parts();
    // NOTE: AVG art. 28 lid 9 and BW 2:45: the applicant accepts both texts for the vereniging,
    // declaring the authority to represent it (#759, decision 2).
    if agreement::required() && !input.accepted {
        invalid!(accepted => "agreementAccepted");
    }
    let mut applying = match reached(&session, Page::Account) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect),
    };
    refuse_past_the_limits(&request, &limits).await?;
    let locale = session.get::<Locale>("locale").unwrap_or_default();
    let code = send_code(&input.email, locale, &limits).await?;
    applying.account = Some(Account {
        applicant: Person {
            name: input.name,
            email: input.email,
        },
        board_role: input.board_role,
        code,
        confirmed: false,
    });
    applying.enrolment = None;
    session.put(SIGNUP, applying);

    Ok(redirect_to(Page::Code))
}
