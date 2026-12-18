// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The signup of a new vereniging, one step per page (`docs/ARCHITECTURE.md` 4.3 and 4.4): the
//! applicant's address and its code, the vereniging, the boekjaar and the role address, then the
//! passkey that founds the pending administration.

pub mod boekjaar;
pub mod code;
pub mod email;
pub mod passkey;
pub mod vereniging;

use aws_lc_rs::digest::{SHA256, digest};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};
use webauthn_rs::prelude::PasskeyRegistration;

use crate::models::{Person, SignupCode, SignupVereniging, UserId, VerenigingId};

pub(crate) const SIGNUP: &str = "signup";

/// The step a page of the signup shows.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Step {
    Email = 1,
    Code,
    Vereniging,
    Boekjaar,
    Passkey,
}

/// The boekjaar and the address of the bestuur a signup gave.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Year {
    pub start: Date,
    pub role_address: String,
}

/// The ids taken for the vereniging and the account a passkey founds, with its challenge.
#[derive(Serialize, Deserialize)]
pub(crate) struct Enrolment {
    pub vereniging: VerenigingId,
    pub user: UserId,
    pub state: PasskeyRegistration,
}

/// A signup in progress, kept in the session that started it (ASVS 5.0 6.6.2).
#[derive(Serialize, Deserialize)]
pub(crate) struct Applying {
    pub applicant: Person,
    pub code: SignupCode,
    pub confirmed: bool,
    pub vereniging: Option<SignupVereniging>,
    pub year: Option<Year>,
    pub enrolment: Option<Enrolment>,
}

impl Applying {
    /// Returns the first step this signup has not done.
    fn next(&self) -> Step {
        if !self.confirmed {
            Step::Code
        } else if self.vereniging.is_none() {
            Step::Vereniging
        } else if self.year.is_none() {
            Step::Boekjaar
        } else {
            Step::Passkey
        }
    }
}

/// Returns the signup of the session when it reached `step`, or the redirect to the step it is at.
pub(crate) fn reached(session: &Session, step: Step) -> Result<Applying, Redirect> {
    match session.get::<Applying>(SIGNUP) {
        Some(applying) if applying.next() >= step => Ok(applying),
        Some(applying) => Err(redirect_to(applying.next())),
        None => Err(redirect_to(Step::Email)),
    }
}

/// Returns the redirect to the page of `step`.
pub(crate) fn redirect_to(step: Step) -> Redirect {
    match step {
        Step::Email => redirect!(email::show),
        Step::Code => redirect!(code::show),
        Step::Vereniging => redirect!(vereniging::show),
        Step::Boekjaar => redirect!(boekjaar::show),
        Step::Passkey => redirect!(passkey::show),
    }
}

/// Returns the key the cache counts an e-mail address under, a hash rather than the address.
pub(crate) fn address_key(email: &str) -> String {
    digest(&SHA256, email.to_lowercase().as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
