// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The request of a new bestuur to take an administration over, the fallback when no role holder
//! is left or answers (#557, `docs/ARCHITECTURE.md` 4.3): the applicant with the KvK number, the
//! code that confirms the address, and the signed KvK extract that names the applicant.

pub mod applicant;
pub mod code;
pub mod extract;

use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{BoardRole, Person, SignupCode, VerenigingId};

pub(crate) const TAKEOVER: &str = "takeover";

/// The pages of the request, in order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Page {
    Applicant,
    Code,
    Extract,
}

/// A request in progress, kept in the session that started it (ASVS 5.0 6.6.2).
#[derive(Serialize, Deserialize)]
pub(crate) struct Taking {
    pub vereniging: VerenigingId,
    pub kvk: String,
    pub applicant: Person,
    pub board_role: BoardRole,
    pub code: SignupCode,
    pub confirmed: bool,
}

impl Taking {
    fn next(&self) -> Page {
        if self.confirmed { Page::Extract } else { Page::Code }
    }
}

/// Returns the request of the session when it reached `page`, or the redirect to the page it is at.
pub(crate) fn reached(session: &Session, page: Page) -> Result<Taking, Redirect> {
    match session.get::<Taking>(TAKEOVER) {
        Some(taking) if taking.next() >= page => Ok(taking),
        Some(taking) => Err(redirect_to(taking.next())),
        None => Err(redirect_to(Page::Applicant)),
    }
}

/// Returns the redirect to `page`.
pub(crate) fn redirect_to(page: Page) -> Redirect {
    match page {
        Page::Applicant => redirect!(applicant::show),
        Page::Code => redirect!(code::show),
        Page::Extract => redirect!(extract::show),
    }
}

/// Says the request was sent, and that the role holders have 14 days to object.
pub async fn show() -> InertiaPage {
    inertia::render("Auth/Takeover", props! { page => "sent" })
}
