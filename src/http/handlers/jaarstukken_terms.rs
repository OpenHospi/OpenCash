// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The term of the jaarstukken: the months the statuten give, and an extension by the ALV.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::models::{BoekjaarId, BoekjaarPolicy, ExtensionError, JaarstukkenTerm, User};

/// The months after the boekjaar the statuten give.
// NOTE: BW 2:48 lid 1 gives six months; BW 2:25 lets the statuten not go beyond it.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct Months {
    #[validate(
        required.message("jaarstukkenMonths"),
        min_value(1).message("jaarstukkenMonths"),
        max_value(6).message("jaarstukkenMonths")
    )]
    months: i16,
}

/// The extension the ALV decided: until when, and the date of that ALV.
#[laravel::input]
#[validate(authorize(BoekjaarPolicy::manage))]
pub struct NewExtension {
    #[validate(required.message("required"))]
    until: Date,
    #[validate(required.message("required"))]
    alv_on: Date,
}

/// Sets the months of the statuten.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Months>,
) -> laravel::Result<Redirect> {
    JaarstukkenTerm::set_months(&user, input.months).await?;

    Ok(Redirect::back())
}

/// Records the extension of the term of the boekjaar.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(boekjaar): Params<BoekjaarId>,
    Valid(input): Valid<NewExtension>,
) -> laravel::Result<Redirect> {
    match JaarstukkenTerm::extend(&user, boekjaar, input.until, input.alv_on).await {
        Ok(()) => Ok(Redirect::back()),
        Err(error) => match error.downcast_ref::<ExtensionError>() {
            Some(ExtensionError::NotLater(due)) => invalid!(until => format!("extensionNotLater|{due}")),
            Some(ExtensionError::AlvBeforeEnd) => invalid!(alv_on => "alvOn"),
            None => Err(error),
        },
    }
}
