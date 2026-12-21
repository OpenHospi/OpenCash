// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The second step: the vereniging's name, kind, place, boekjaar, btw and role address, and for a
//! vereniging without KvK number a description and a public link.

use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use opencash_money::Cents;
use serde_json::json;

use super::{Page, SIGNUP, reached, redirect_to};
use crate::kvk::KvkCheck;
use crate::models::{SignupVereniging, VerenigingKind};

/// The vereniging, as the applicant describes it.
// NOTE: docs/ARCHITECTURE.md 4.3 and 4.9: the boekjaar start has no default; the role address
// (`bestuur@`) gets the notices about retention and inactivity.
#[laravel::input]
#[validate(anyone)]
pub struct Vereniging {
    #[validate(required.message("name"), max_length(200).message("name"))]
    name: String,
    #[validate(required.message("kindChoice"))]
    kind: VerenigingKind,
    #[validate(required.message("city"), max_length(100).message("city"))]
    city: String,
    #[validate(required.message("yearStart"), date.message("yearStart"))]
    year_start: Date,
    #[validate(required.message("btwChoice"))]
    btw_plichtig: bool,
    #[transform(lowercase)]
    #[validate(required.message("email"), email.message("email"), max_length(254).message("email"))]
    role_address: String,
    #[validate(max_length(500).message("about"))]
    about: Option<String>,
    #[validate(url("https").message("link"), max_length(500).message("link"))]
    link: Option<String>,
    /// In cents; the applicant may leave it for the penningmeester to set under Vaste activa.
    #[validate(min_value(1).message("assetAmount"))]
    activeringsgrens: Option<i64>,
}

/// Shows the fields of the vereniging, filled from the signup or from what the KvK source listed.
pub async fn show(session: Session) -> laravel::Result<Response> {
    let applying = match reached(&session, Page::Vereniging) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect.into_response()),
    };
    let found = applying
        .found
        .as_ref()
        .map(|found| json!({ "number": found.number, "name": found.answer.name, "city": found.answer.city }));

    Ok(inertia::render(
        "Auth/Signup",
        props! {
            page => "vereniging",
            step => Page::Vereniging.step(),
            found => found,
            vereniging => applying.vereniging,
        },
    )
    .into_response())
}

/// Keeps the vereniging in the signup and goes on to the account.
pub async fn store(session: Session, Valid(input): Valid<Vereniging>) -> laravel::Result<Redirect> {
    let mut applying = match reached(&session, Page::Vereniging) {
        Ok(applying) => applying,
        Err(redirect) => return Ok(redirect),
    };
    let (kvk_number, kvk_check, about, link) = match &applying.found {
        Some(found) => (Some(found.number.clone()), found.answer.check, None, None),
        None => {
            let Some(about) = input.about.filter(|about| !about.trim().is_empty()) else {
                invalid!(about => "about");
            };
            let Some(link) = input.link else {
                invalid!(link => "link");
            };
            (None, KvkCheck::None, Some(about), Some(link))
        }
    };
    applying.vereniging = Some(SignupVereniging {
        name: input.name,
        kvk_number,
        kvk_check,
        about,
        link,
        city: input.city,
        kind: input.kind,
        btw_plichtig: input.btw_plichtig,
        boekjaar_start: input.year_start,
        role_address: input.role_address,
        activeringsgrens: input.activeringsgrens.map(Cents::new).transpose()?,
    });
    // A changed vereniging needs a new challenge, so the passkey founds what was shown.
    applying.enrolment = None;
    session.put(SIGNUP, applying);

    Ok(redirect_to(Page::Account))
}
