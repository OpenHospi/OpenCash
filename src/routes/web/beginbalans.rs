// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The opening balance, typed or from an audit file.

use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;

use crate::http::handlers::{beginbalans, xaf_import_confirmations, xaf_imports};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/beginbalans", beginbalans::show);
    route.post("/beginbalans", beginbalans::store);
    // Two years of at most 32 MB each, with room for the form around them.
    route
        .post("/beginbalans/xaf", xaf_imports::store)
        .middleware(LimitUploads::megabytes(65));
    route.get("/beginbalans/xaf", xaf_imports::show);
    route.delete("/beginbalans/xaf", xaf_imports::destroy);
    route.post("/beginbalans/xaf/bevestiging", xaf_import_confirmations::store);
}
