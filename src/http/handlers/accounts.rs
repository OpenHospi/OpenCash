// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The penningmeester's changes to the chart of accounts under Instellingen, Rekeningschema:
//! adding, renaming, translating, renumbering, moving to another RGS code, enabling and disabling
//! an account (docs/ARCHITECTURE.md 4.8).

use laravel::auth::Authenticated;
use laravel::db::{self, DatabaseError};
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};

use crate::models::{Account, AccountChange, AccountId, NewAccount, User, Vereniging};

#[laravel::input]
#[validate(authenticated)]
pub struct Addition {
    #[validate(required.message("required"))]
    number: String,
    #[validate(required.message("required"), max_length(100).message("nameLength"))]
    name: String,
    /// The English name; the Dutch one when it is left empty.
    #[validate(max_length(100).message("nameLength"))]
    name_en: Option<String>,
    #[validate(required.message("required"))]
    rgs_code: String,
    /// The penningmeester keeps a first digit off the side of the RGS code.
    confirm_side: Option<bool>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Change {
    #[validate(required.message("required"))]
    number: Sometimes<String>,
    #[validate(required.message("required"), max_length(100).message("nameLength"))]
    name: Sometimes<String>,
    #[validate(required.message("required"), max_length(100).message("nameLength"))]
    name_en: Sometimes<String>,
    #[validate(required.message("required"))]
    rgs_code: Sometimes<String>,
    enabled: Sometimes<bool>,
    vrijgesteld: Sometimes<bool>,
    confirm_side: Option<bool>,
}

/// Adds an account under an RGS code; it starts enabled.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<Addition>,
) -> laravel::Result<Redirect> {
    side_confirmed(&input.number, &input.rgs_code, input.confirm_side)?;
    let name_en = input
        .name_en
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| input.name.clone());
    let account = NewAccount {
        number: input.number,
        name: input.name,
        name_en,
        rgs_code: input.rgs_code,
        kostenplaats_id: None,
    };
    // A savepoint, so the request can still read what the refusal concerns.
    if let Err(error) = db::transaction(async |_| Account::add(&user, account).await).await {
        return refused(&user, error).await;
    }

    Ok(Redirect::back())
}

/// Renames, translates, renumbers, moves to another RGS code, enables or disables an account.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<AccountId>,
    Valid(input): Valid<Change>,
) -> laravel::Result<Redirect> {
    let mut account = Account::query()
        .filter(Account::vereniging_id.eq(user.vereniging_id) & Account::id.eq(id))
        .lock_for_update()
        .first_or_fail()
        .await?;
    if !input.number.is_missing() || !input.rgs_code.is_missing() {
        let number = input.number.present().unwrap_or(&account.number);
        let rgs_code = input.rgs_code.present().unwrap_or(&account.rgs_code);
        side_confirmed(number, rgs_code, input.confirm_side)?;
    }
    let change = AccountChange {
        number: input.number,
        name: input.name,
        name_en: input.name_en,
        rgs_code: input.rgs_code,
        enabled: input.enabled,
        kostenplaats_id: Sometimes::Missing,
        vrijgesteld: input.vrijgesteld,
    };
    if let Err(error) = db::transaction(async |_| Account::change(&user, &mut account, change).await).await {
        return refused(&user, error).await;
    }

    Ok(Redirect::back())
}

// NOTE: docs/ARCHITECTURE.md 4.8: the rubrieken are a custom without a norm, so a first digit off
// the side of the RGS code warns, and the penningmeester may keep it.
fn side_confirmed(number: &str, rgs_code: &str, confirmed: Option<bool>) -> laravel::Result<()> {
    if confirmed != Some(true) && !Account::fits_side(number, rgs_code) {
        invalid!(number => "accountSide");
    }

    Ok(())
}

/// Puts the database's refusal of an account on the field it concerns.
// NOTE: BW 2:10 lid 1 and AWR art. 52 lid 1, as the accounts migration enforces them: an account
// with postings keeps its side, and is disabled only without a balance in an open boekjaar.
async fn refused(user: &User, error: laravel::Error) -> laravel::Result<Redirect> {
    let server = error
        .downcast_ref::<DatabaseError>()
        .and_then(DatabaseError::as_server_error);
    match server.and_then(|server| server.constraint.as_deref()) {
        Some("accounts_number_check") => {
            let length = Vereniging::find_or_fail(user.vereniging_id)
                .await?
                .account_number_length;
            invalid!(number => format!("accountNumber|{length}"));
        }
        Some("accounts_side_kept") => invalid!(rgs_code => "accountSideKept"),
        Some("accounts_disabled_balance") => invalid!(enabled => "accountBalance"),
        _ if db::is_unique_violation(&error) => invalid!(number => "numberTaken"),
        _ if db::is_foreign_key_violation(&error) => invalid!(rgs_code => "rgsBookable"),
        _ => Err(error),
    }
}
