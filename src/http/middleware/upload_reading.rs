// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::http::{Next, UploadedFile, middleware};
use laravel::prelude::*;
use laravel::validation::Validate;
use serde::Deserialize;

use super::sign_in_scope::{SIGNED_IN, SignedIn};
use crate::http::handlers::{declaraties, documents, entry_documents, journal_entries};
use crate::models::Document;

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
        let files = if request.route_is(documents::store) {
            request.load_input().await?;
            request.validate::<Files>().await.map(|form| form.files).ok()
        } else if request.route_is(journal_entries::store) || request.route_is(entry_documents::store) {
            request.load_input().await?;
            request
                .validate::<File>()
                .await
                .ok()
                .and_then(|form| form.files)
                .map(|file| vec![file])
        } else if request.route_is(declaraties::store) {
            request.load_input().await?;
            request
                .validate::<Receipt>()
                .await
                .ok()
                .and_then(|form| form.receipt)
                .map(|file| vec![file])
        } else {
            None
        };
        for file in files.iter().flatten() {
            // The handler gets the same remembered refusal and shows it on the form.
            let _refusal = Document::read(file).await;
        }
    }

    Ok(next.run(request).await)
}
