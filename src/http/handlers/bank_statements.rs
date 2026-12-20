// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The upload of a camt.053 statement file, or a ZIP file of them, into Te verwerken.

use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::inertia::Inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use opencash_bank::{ArchiveError, ErrorKind, MAX_FILE_BYTES};
use serde_json::json;

use crate::http::handlers::te_verwerken;
use crate::models::{BankError, BankStatement, MAX_UPLOAD_BYTES, User};
use crate::scan;

// The validation attribute takes a literal only.
const _: () = assert!(MAX_UPLOAD_BYTES == 10240 * 1024);
// The message `bankEntrySize` names 16 MB.
const _: () = assert!(MAX_FILE_BYTES == 16 * 1024 * 1024);

// NOTE: laravel-rust 0.4 validation.md, "Files": XML has nothing in its contents that `mimes`
// recognises, so the name is checked here, the reader refuses any file that is no camt.053, and
// the handler holds a ZIP file's name to its detected contents (OWASP ASVS 5.0 5.2.2).
/// One statement file, or a ZIP file of them, of at most [`MAX_UPLOAD_BYTES`].
#[laravel::input]
#[validate(authenticated)]
pub struct Upload {
    #[validate(
        required.message("required"),
        extensions("xml", "zip").message("bankKind"),
        max_kilobytes(10240).message("bankSize")
    )]
    pub file: UploadedFile,
}

/// Stores the new lines of the file; they wait in Te verwerken. Lines on days Ponto reads are left
/// out, and the page says so.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    inertia: Inertia,
    Valid(upload): Valid<Upload>,
) -> laravel::Result<Redirect> {
    let zip = upload
        .file
        .client_extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"));
    if zip != (upload.file.extension() == Some("zip")) {
        invalid!(file => "bankKind");
    }
    let bytes = upload.file.bytes().await?;
    if let Err(scan) = scan::check(&bytes).await {
        invalid!(file => scan.message());
    }
    match BankStatement::import(&user, bytes, zip).await {
        Ok(imported) => {
            if let Some(from) = imported.ponto_from {
                inertia.flash("pontoSkipped", json!({ "lines": imported.skipped, "from": from }));
            }
            Ok(redirect!(te_verwerken::index))
        }
        Err(error) => match error.downcast_ref::<BankError>() {
            Some(BankError::Unreadable(read)) if read.kind == ErrorKind::NotEuro => invalid!(file => "bankNotEuro"),
            Some(BankError::Unreadable(_)) => invalid!(file => "bankUnreadable"),
            Some(BankError::UnreadableEntry(_, read)) if read.kind == ErrorKind::NotEuro => {
                invalid!(file => "bankNotEuro")
            }
            Some(BankError::UnreadableEntry(name, read)) if matches!(read.kind, ErrorKind::TooLarge(_)) => {
                invalid!(file => format!("bankEntrySize|{name}"))
            }
            Some(BankError::UnreadableEntry(name, _)) => invalid!(file => format!("bankEntryUnreadable|{name}")),
            Some(BankError::Archive(archive)) => invalid!(file => match archive {
                ArchiveError::Damaged => "bankZipDamaged".to_owned(),
                ArchiveError::TooManyEntries => "bankZipEntries".to_owned(),
                ArchiveError::TooLarge => "bankZipSize".to_owned(),
                ArchiveError::Empty => "bankZipEmpty".to_owned(),
                ArchiveError::Encrypted(name) => format!("bankZipEncrypted|{name}"),
                ArchiveError::Path(name) | ArchiveError::Link(name) => format!("bankZipPath|{name}"),
                ArchiveError::Nested(name) => format!("bankZipNested|{name}"),
                ArchiveError::NotStatement(name) => format!("bankZipNotStatement|{name}"),
            }),
            Some(BankError::NoIban) => invalid!(file => "bankNoIban"),
            // The message names the account by its last four characters only.
            Some(BankError::UnknownAccount(masked)) => {
                invalid!(file => format!("bankUnknownAccount|{masked}"))
            }
            _ => Err(error),
        },
    }
}
