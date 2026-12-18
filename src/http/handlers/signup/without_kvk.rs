// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The first step for a vereniging without KvK registration, which goes straight to its details.

use laravel::config::Section;
use laravel::prelude::*;

use super::{Applying, Page, SIGNUP, redirect_to, refuse_past_the_limits};
use crate::config::signup::SignupLimits;

/// Starts a signup without a KvK number.
// NOTE: docs/ARCHITECTURE.md 4.3: a vereniging without KvK registration may sign up, without the
// check, with a short description and a public link for the review.
pub async fn store(session: Session, limits: Section<SignupLimits>, request: Request) -> laravel::Result<Redirect> {
    refuse_past_the_limits(&request, &limits).await?;
    session.put(SIGNUP, Applying::start(None));

    Ok(redirect_to(Page::Vereniging))
}
