// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The upload of a signed KvK extract, which moves a pending application up the review queue.

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::http::{RequestId, UploadedFile};
use laravel::inertia::Inertia;
use laravel::prelude::*;

use crate::config::signup::KvkExtractTrust;
use crate::http::handlers::home;
use crate::kvk::extract::Outcome;
use crate::models::{KvkExtract, KvkExtractPolicy, User};

/// The digitally signed extract KvK sells as a PDF, of at most 5 MB.
// NOTE: laravel-rust 0.4 validation.md, "Files": `mimes` checks the contents, so only a PDF passes
// (OWASP ASVS 5.0 5.2.2); the verifier reads it in memory and nothing stores it.
#[laravel::input]
#[validate(authorize(KvkExtractPolicy::upload))]
pub struct Upload {
    #[validate(
        required.message("required"),
        mimes("pdf").message("kvkExtractKind"),
        max_kilobytes(5120).message("kvkExtractSize")
    )]
    pub file: UploadedFile,
}

/// Checks the extract and shows what the check found on the overview.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    request_id: RequestId,
    inertia: Inertia,
    trust: Section<KvkExtractTrust>,
    Valid(upload): Valid<Upload>,
) -> laravel::Result<Redirect> {
    let pdf = upload.file.bytes().await?.to_vec();
    let checked = KvkExtract::check(&user, pdf, &trust, &request_id.to_string()).await?;
    if checked.outcome == Outcome::Passed {
        inertia.flash("kvkExtract", "passed");
    }

    Ok(redirect!(home::show))
}
