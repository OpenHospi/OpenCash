// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Documents and their files.

use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;

use crate::http::handlers::{document_currents, document_details, document_files, document_pages, documents};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    // Five files of at most 10 MB each, with room for the form around them.
    route
        .post("/documenten", documents::store)
        .middleware(LimitUploads::megabytes(51));
    route.get("/documenten", documents::index);
    route.put("/documenten/{document}/gegevens", document_details::update);
    route.put("/documenten/{document}/actueel", document_currents::update);
    route.get("/documenten/{document}/bestand", document_files::show);
    route.get("/documenten/{document}/pagina/{page}", document_pages::show);
}
