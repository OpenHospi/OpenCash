// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The resultaatbestemming of a boekjaar, which the penningmeester confirms at the year end
//! (docs/ARCHITECTURE.md 4.8 and 4.12).

use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::Locale;
use crate::models::{
    AccountId, Bestemming, BestemmingError, BestemmingLine, BoekjaarId, LedgerPolicy, Resultaatbestemming, User,
};
use opencash_money::Cents;

/// The additions and withdrawals per bestemmingsreserve, by account id, in cents.
#[laravel::input]
#[validate(authorize(LedgerPolicy::configure))]
pub struct Confirmation {
    #[validate(each(min_value(0).message("budgetAmount")))]
    added: HashMap<String, i64>,
    #[validate(each(min_value(0).message("budgetAmount")))]
    withdrawn: HashMap<String, i64>,
}

/// Books the resultaatbestemming as one entry on the last day of the boekjaar.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(boekjaar): Params<BoekjaarId>,
    session: Session,
    Valid(input): Valid<Confirmation>,
) -> laravel::Result<Redirect> {
    let mut lines: Vec<BestemmingLine> = Vec::new();
    for (key, cents, added) in input
        .added
        .iter()
        .map(|(key, cents)| (key, *cents, true))
        .chain(input.withdrawn.iter().map(|(key, cents)| (key, *cents, false)))
    {
        let account: AccountId = key.parse().ok().or_abort(422)?;
        let line = match lines.iter_mut().find(|line| line.account == account) {
            Some(line) => line,
            None => {
                lines.push(BestemmingLine {
                    account,
                    added: Cents::ZERO,
                    withdrawn: Cents::ZERO,
                });
                lines.last_mut().or_abort(500)?
            }
        };
        if added {
            line.added = Cents::new(cents)?;
        } else {
            line.withdrawn = Cents::new(cents)?;
        }
    }
    lines.sort_by_key(|line| i64::from(line.account));
    let description = match session.get("locale").unwrap_or_default() {
        Locale::En => "Appropriation of the result",
        Locale::Nl => "Resultaatbestemming",
    };
    let bestemming = Bestemming {
        lines,
        description: description.to_owned(),
    };
    match Resultaatbestemming::book(&user, "POST /jaarafsluiting/resultaatbestemming", boekjaar, bestemming).await {
        Ok(_) => Ok(Redirect::back()),
        Err(error) => match error.downcast_ref::<BestemmingError>() {
            Some(BestemmingError::NoAccount(code)) => invalid!(bestemming => format!("assetNoAccount|{code}")),
            Some(BestemmingError::Booked) => invalid!(bestemming => "bestemmingBooked"),
            Some(BestemmingError::Nothing) => invalid!(bestemming => "bestemmingNothing"),
            Some(BestemmingError::Line) => invalid!(bestemming => "budgetAmount"),
            None => Err(error),
        },
    }
}
