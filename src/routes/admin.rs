// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::prelude::*;

use crate::http::handlers::admin::{
    aanmeldingen, approvals, google, holds, kvk_number_approvals, kvk_number_rejections, logo_approvals,
    logo_rejections, logos, notices, objection_decisions, objections, questions, rejections, sign_in, signups, storage,
    suspensions, takeovers, verenigingen,
};
use crate::http::middleware::{admin, on_admin_connection};

/// The pages of the admin dashboard, at the root of its own host or under `/admin` locally.
pub fn routes(route: &mut Router) {
    route.middleware(on_admin_connection).group(|route| {
        route.get("/sign-in", sign_in::show);
        route.get("/auth/google/redirect", google::redirect);
        route.middleware(admin).group(|route| {
            route.get("/", verenigingen::index);
            route.get("/aanmeldingen", aanmeldingen::index);
            route.put("/aanmeldingen/open", signups::update);
            route.post(
                "/kvk-nummers/{admin_kvk_number_request}/approval",
                kvk_number_approvals::store,
            );
            route.post(
                "/kvk-nummers/{admin_kvk_number_request}/rejection",
                kvk_number_rejections::store,
            );
            route.get("/verenigingen/{admin_vereniging}", verenigingen::show);
            route.post("/verenigingen/{admin_vereniging}/approval", approvals::store);
            route.post("/verenigingen/{admin_vereniging}/questions", questions::store);
            route.post("/verenigingen/{admin_vereniging}/rejection", rejections::store);
            route.post("/verenigingen/{admin_vereniging}/suspension", suspensions::store);
            route.delete("/verenigingen/{admin_vereniging}/suspension", suspensions::destroy);
            route.post("/verenigingen/{admin_vereniging}/hold", holds::store);
            route.delete("/verenigingen/{admin_vereniging}/hold", holds::destroy);
            route.post("/verenigingen/{admin_vereniging}/objection", objections::store);
            route.post(
                "/verenigingen/{admin_vereniging}/objection/decision",
                objection_decisions::store,
            );
            route.post("/verenigingen/{admin_vereniging}/takeover", takeovers::store);
            route.delete("/verenigingen/{admin_vereniging}/takeover", takeovers::destroy);
            route.get("/opslag", storage::index);
            route.get("/logos", logos::index);
            route.get("/logos/{admin_logo}", logos::show);
            route.post("/logos/{admin_logo}/approval", logo_approvals::store);
            route.post("/logos/{admin_logo}/rejection", logo_rejections::store);
            route.post("/notices", notices::store);
            route.delete("/sign-in", sign_in::destroy);
        });
    });
    route.fallback(async || laravel::abort(404));
}

/// The return from Google: on the dashboard's own host, or at the root of the app's host locally,
/// where the local OAuth client is registered (`http://localhost:8000/auth/google/callback`).
pub fn callback(route: &mut Router) {
    route
        .get("/auth/google/callback", google::callback)
        .middleware(on_admin_connection);
}
