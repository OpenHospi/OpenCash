// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's answer to a question of the OpenCash team on the signup.

use laravel::auth::Authenticated;
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::models::User;
use crate::models::decision::DecisionNotice;

/// The answer to one question.
#[laravel::input]
#[validate(anyone)]
pub struct Answer {
    #[validate(required.message("reviewAnswer"), max_length(2000).message("reviewAnswerLength"))]
    answer: String,
}

/// Stores the answer and tells the team; a question answered already keeps its first answer.
// NOTE: docs/ARCHITECTURE.md 4.3: the vereniging stays pending while the team reads the answer.
pub async fn store(
    Authenticated(actor): Authenticated<User>,
    Params(question): Params<i64>,
    inertia: Inertia,
    Valid(input): Valid<Answer>,
) -> laravel::Result<Redirect> {
    laravel::abort_if(
        !DecisionNotice::store_answer(&actor, question, &input.answer).await?,
        409,
    )?;
    inertia.flash("answered", true);

    Ok(Redirect::back())
}
