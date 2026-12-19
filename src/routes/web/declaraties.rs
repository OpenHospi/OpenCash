// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Declaraties, their review and their payment files.

use laravel::http::middleware::LimitUploads;
use laravel::prelude::*;

use crate::http::handlers::{
    declaratie_approvals, declaratie_overview, declaratie_queue, declaratie_receipts, declaratie_rejections,
    declaratie_settings, declaraties, payment_file_releases, payment_files,
};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/declaraties", declaraties::index);
    // One receipt of at most 10 MB, with room for the form around it.
    route
        .post("/declaraties", declaraties::store)
        .middleware(LimitUploads::megabytes(11));
    route.get("/declaraties/beoordelen", declaratie_queue::index);
    route.get("/declaraties/alle", declaratie_overview::index);
    route.get("/declaraties/uitbetalen", payment_files::index);
    route.post("/declaraties/betaalbestanden", payment_files::store);
    route.get("/declaraties/betaalbestanden/{file}", payment_files::show);
    route.get("/declaraties/{declaratie}", declaraties::show);
    route.get("/declaraties/{declaratie}/bon/{page}", declaratie_receipts::show);
    route.post("/declaraties/{declaratie}/goedkeuring", declaratie_approvals::store);
    route.post("/declaraties/{declaratie}/afwijzing", declaratie_rejections::store);
    route.post("/declaraties/{declaratie}/vrijgave", payment_file_releases::store);
    route.get("/settings/declaraties", declaratie_settings::index);
    route.put("/settings/declaraties", declaratie_settings::update);
}
