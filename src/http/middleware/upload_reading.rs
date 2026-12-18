// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::http::{Next, UploadedFile, middleware};
use laravel::prelude::*;
use laravel::validation::{InvalidInput, Validate};
use serde::Deserialize;

use super::sign_in_scope::{SIGNED_IN, SignedIn};
use crate::http::handlers::{declaraties, documents, entry_documents, journal_entries};
use crate::models::{Document, DocumentError, MAX_SLOT_WAIT};

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct Files {
    #[serde(default)]
    files: Vec<UploadedFile>,
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct File {
    files: Option<UploadedFile>,
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
struct Receipt {
    receipt: Option<UploadedFile>,
}

/// Reads the documents a signed-in form uploads before `scope_to_vereniging` takes the request's
/// database connection, so the seconds a read may take hold no connection and no lock.
/// [`Document::read`] remembers each result for the handler.
#[middleware]
pub async fn read_uploads(session: Session, mut request: Request, next: Next) -> laravel::Result<Response> {
    let signed_in = session.get::<SignedIn>(SIGNED_IN).is_some();
    if signed_in {
        // A form whose shape is wrong reads nothing here; the handler's own input type refuses it.
        let (field, files) = if request.route_is(documents::store) {
            request.load_input().await?;
            ("files", request.validate::<Files>().await.map(|form| form.files).ok())
        } else if request.route_is(journal_entries::store) || request.route_is(entry_documents::store) {
            request.load_input().await?;
            let file = request.validate::<File>().await.ok().and_then(|form| form.files);
            ("files", file.map(|file| vec![file]))
        } else if request.route_is(declaraties::store) {
            request.load_input().await?;
            let file = request.validate::<Receipt>().await.ok().and_then(|form| form.receipt);
            ("receipt", file.map(|file| vec![file]))
        } else {
            ("", None)
        };
        for file in files.iter().flatten() {
            // Any other refusal is remembered, and the handler shows it on the form.
            if let Err(DocumentError::Busy) = Document::read(file).await {
                return Err(busy(&request, field));
            }
        }
    }

    Ok(next.run(request).await)
}

/// Refuses a form whose upload found no decode slot in time, before anything of it is written: a
/// browser form gets the message on its field and keeps its input, a JSON client a `503`; both are
/// told when to try again.
// NOTE: laravel-rust 0.4 errors.md, "Headers": an error carries its headers whether it renders as
// JSON or HTML; invalid_input.rs `render` redirects back with the input only for a 422.
fn busy(request: &Request, field: &str) -> laravel::Error {
    let retry = MAX_SLOT_WAIT.as_secs().to_string();
    let error = if request.expects_json() {
        laravel::abort(503)
    } else {
        InvalidInput::new().with(field, "documentBusy").into()
    };
    error.with_header("retry-after", retry)
}
