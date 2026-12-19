// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The last page: the signed KvK extract that names the applicant as bestuurder, which files the
//! request.

use aws_lc_rs::digest::{SHA256, digest};
use laravel::config::Section;
use laravel::http::{RequestId, UploadedFile};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use super::{Page, TAKEOVER, reached};
use crate::config::signup::KvkExtractTrust;
use crate::http::middleware::network;
use crate::kvk::extract::{self, Outcome};
use crate::models::{NamingExtract, TakeoverError, TakeoverRequest};

/// Checks of an extract one network may ask a day, each a signature, a timestamp and revocation
/// to verify.
// NOTE: ASVS 5.0 2.4.1: no specification sets the number; our own design.
const CHECKS_PER_DAY: u32 = 10;

/// The digitally signed extract KvK sells as a PDF, of at most 5 MB.
// NOTE: laravel-rust 0.4 validation.md, "Files": `mimes` checks the contents, so only a PDF passes
// (OWASP ASVS 5.0 5.2.2); the verifier reads it in memory and nothing stores it.
#[laravel::input]
#[validate(anyone)]
pub struct Upload {
    #[validate(
        required.message("required"),
        mimes("pdf").message("kvkExtractKind"),
        max_kilobytes(5120).message("kvkExtractSize")
    )]
    pub file: UploadedFile,
}

/// Shows the field for the extract.
pub async fn show(session: Session) -> Response {
    match reached(&session, Page::Extract) {
        Ok(taking) => inertia::render(
            "Auth/Takeover",
            props! { page => "extract", name => taking.applicant.name },
        )
        .into_response(),
        Err(redirect) => redirect.into_response(),
    }
}

/// Checks the extract and files the request when it passed and names the applicant; any other
/// outcome says why and files nothing.
pub async fn store(
    session: Session,
    request_id: RequestId,
    trust: Section<KvkExtractTrust>,
    input: ValidRequest<Upload>,
) -> laravel::Result<Redirect> {
    let (upload, request) = input.into_parts();
    let taking = match reached(&session, Page::Extract) {
        Ok(taking) => taking,
        Err(redirect) => return Ok(redirect),
    };
    rate_limit::attempt(
        &format!("takeover-extracts|address:{}", network(request.ip())),
        Limit::per_day(CHECKS_PER_DAY),
    )
    .await??;
    let pdf = upload.file.bytes().await?.to_vec();
    let sha256 = digest(&SHA256, &pdf)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let anchor = extract::anchor(trust.trusted_list.as_deref())?;
    let found = extract::check(
        pdf,
        anchor,
        &taking.kvk,
        &taking.applicant.name,
        laravel::now().timestamp(),
    )
    .await?;
    let Some(naming) = NamingExtract::of(&found, sha256) else {
        let reason = match found.outcome {
            Outcome::Passed => "not_bestuurder".to_owned(),
            outcome => serde_json::to_value(outcome)?.as_str().unwrap_or_default().to_owned(),
        };
        invalid!(file => format!("takeoverExtract|{reason}"));
    };
    let filed = TakeoverRequest::file(
        taking.vereniging,
        &taking.applicant,
        taking.board_role,
        naming,
        &request_id.to_string(),
    )
    .await;
    match filed {
        Ok(_) => {
            session.forget(TAKEOVER);
            Ok(redirect!(super::show))
        }
        Err(error) => match error.downcast_ref::<TakeoverError>() {
            Some(TakeoverError::Open) => invalid!(file => "takeoverOpen"),
            Some(TakeoverError::RoleHolder) => invalid!(file => "takeoverRoleHolder"),
            Some(TakeoverError::Closed) => invalid!(file => "takeoverClosed"),
            _ => Err(error),
        },
    }
}
