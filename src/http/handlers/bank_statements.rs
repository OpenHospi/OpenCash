// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The upload of a camt.053 statement file into Te verwerken.

use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::invalid;
use opencash_bank::ErrorKind;

use crate::http::handlers::te_verwerken;
use crate::models::{BankError, BankStatement, User};

// NOTE: laravel-rust 0.4 validation.md, "Files": XML has nothing in its contents that `mimes`
// recognises, so the name is checked here and the reader refuses any file that is no camt.053.
/// One statement file of at most 10 MB.
#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(
        required.message("required"),
        extensions("xml").message("bankKind"),
        max_kilobytes(10240).message("bankSize")
    )]
    pub file: UploadedFile,
}

/// Stores the new lines of the file; they wait in Te verwerken.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(upload): Valid<Upload>,
) -> laravel::Result<Redirect> {
    let bytes = upload.file.bytes().await?.to_vec();
    match BankStatement::import(&user, bytes).await {
        Ok(_) => Ok(redirect!(te_verwerken::index)),
        Err(error) => match error.downcast_ref::<BankError>() {
            Some(BankError::Unreadable(read)) if read.kind == ErrorKind::NotEuro => invalid!(file => "bankNotEuro"),
            Some(BankError::Unreadable(_)) => invalid!(file => "bankUnreadable"),
            Some(BankError::NoIban) => invalid!(file => "bankNoIban"),
            // The message names the account by its last four characters only.
            Some(BankError::UnknownAccount(masked)) => {
                invalid!(file => format!("bankUnknownAccount|{masked}"))
            }
            _ => Err(error),
        },
    }
}
