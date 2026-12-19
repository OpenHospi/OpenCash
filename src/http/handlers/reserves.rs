// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The purpose and the decision of a reserve, and its release or redesignation
//! (docs/ARCHITECTURE.md 4.8).

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;

use crate::models::{
    AccountId, DecidedBy, KostenplaatsId, LedgerPolicy, PostingError, Reserve, ReserveDetails, Target, Transfer,
    TransferError, User,
};

/// The purpose of a reserve and who decided it when.
#[laravel::input]
#[validate(authorize(LedgerPolicy::configure))]
pub struct Details {
    #[validate(required.message("required"), max_length(500).message("descriptionLength"))]
    purpose: String,
    #[validate(required.message("required"))]
    decided_by: DecidedBy,
    #[validate(required.message("required"))]
    decided_on: Date,
    kostenplaats: Option<KostenplaatsId>,
}

/// A release or a redesignation: to an existing reserve, or to a new bestemmingsreserve with its
/// number, name and purpose.
#[laravel::input]
#[validate(authorize(LedgerPolicy::configure))]
pub struct NewTransfer {
    to: Option<AccountId>,
    #[validate(required_without(to).message("required"))]
    number: Option<String>,
    #[validate(required_without(to).message("required"), max_length(200).message("descriptionLength"))]
    name: Option<String>,
    #[validate(max_length(500).message("descriptionLength"))]
    purpose: Option<String>,
    #[validate(required.message("required"), min_value(1).message("amount"))]
    cents: i64,
    #[validate(required.message("required"), max_length(500).message("descriptionLength"))]
    reason: String,
    #[validate(required.message("required"))]
    decided_by: DecidedBy,
    #[validate(required.message("required"))]
    decided_on: Date,
}

/// Records or changes the purpose and the decision of the reserve.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(account): Params<AccountId>,
    Valid(input): Valid<Details>,
) -> laravel::Result<Redirect> {
    let details = ReserveDetails {
        purpose: input.purpose,
        decided_by: input.decided_by,
        decided_on: input.decided_on,
        kostenplaats: input.kostenplaats,
    };
    Reserve::set(&user, account, details).await?;

    Ok(Redirect::back())
}

/// Posts the release or the redesignation on the decision date.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(account): Params<AccountId>,
    Valid(input): Valid<NewTransfer>,
) -> laravel::Result<Redirect> {
    let target = match (input.to, input.number, input.name) {
        (Some(to), _, _) => Target::Account(to),
        (None, Some(number), Some(name)) => Target::New {
            number,
            purpose: input.purpose.unwrap_or_else(|| name.clone()),
            name,
        },
        _ => invalid!(to => "required"),
    };
    let transfer = Transfer {
        from: account,
        target,
        cents: input.cents,
        reason: input.reason,
        decided_by: input.decided_by,
        decided_on: input.decided_on,
    };
    match Reserve::transfer(&user, "POST /rapporten/reserves/overboeking", transfer).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) => match (
            error.downcast_ref::<TransferError>(),
            error.downcast_ref::<PostingError>(),
        ) {
            (Some(TransferError::Amount(_)), _) => invalid!(cents => "reserveAmount"),
            (Some(TransferError::SameReserve), _) => invalid!(to => "reserveSame"),
            (_, Some(PostingError::NoOpenBoekjaar(_))) => invalid!(decided_on => "assetNoOpenBoekjaar"),
            _ => Err(error),
        },
    }
}
