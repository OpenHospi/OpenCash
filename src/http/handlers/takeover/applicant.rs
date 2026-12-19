// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The first page: the KvK number of the vereniging, and the applicant's name, address and place
//! in the bestuur, which get a code.

use laravel::config::Section;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use super::{Page, TAKEOVER, Taking, redirect_to};
use crate::config::signup::SignupLimits;
use crate::http::handlers::language::Locale;
use crate::http::handlers::signup::send_code;
use crate::kvk::KvkNumber;
use crate::models::{BoardRole, Person, TakeoverRequest};

/// The vereniging and the applicant.
#[laravel::input]
#[validate(anyone)]
pub struct Applicant {
    #[validate(required.message("kvk"), max_length(16).message("kvk"))]
    kvk: String,
    #[validate(required.message("name"), max_length(200).message("name"))]
    name: String,
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    email: String,
    #[validate(required.message("boardRole"))]
    board_role: BoardRole,
}

/// Shows the fields, filled from the request of the session.
pub async fn show(session: Session) -> Response {
    let taking = session.get::<Taking>(TAKEOVER).map(|taking| {
        json!({
            "kvk": taking.kvk,
            "name": taking.applicant.name,
            "email": taking.applicant.email,
            "board_role": taking.board_role,
        })
    });

    inertia::render("Auth/Takeover", props! { page => "applicant", applicant => taking }).into_response()
}

/// Finds the vereniging of the KvK number and e-mails the code, unless the address asked too many
/// codes this hour.
pub async fn store(
    session: Session,
    limits: Section<SignupLimits>,
    Valid(input): Valid<Applicant>,
) -> laravel::Result<Redirect> {
    let Ok(number) = KvkNumber::try_from(input.kvk) else {
        invalid!(kvk => "kvk");
    };
    // NOTE: docs/ARCHITECTURE.md 4.3 (#573): whether a KvK number uses OpenCash is not sensitive;
    // the signup's first step tells it too.
    let Some(vereniging) = TakeoverRequest::vereniging_of(number.as_str()).await? else {
        invalid!(kvk => "takeoverUnknown");
    };
    let locale = session.get::<Locale>("locale").unwrap_or_default();
    let code = send_code(&input.email, locale, &limits).await?;
    session.put(
        TAKEOVER,
        Taking {
            vereniging,
            kvk: number.as_str().to_owned(),
            applicant: Person {
                name: input.name,
                email: input.email,
            },
            board_role: input.board_role,
            code,
            confirmed: false,
        },
    );

    Ok(redirect_to(Page::Code))
}
