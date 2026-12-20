// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::{
    congressus_webhooks, csp_reports, mollie_webhooks, ponto_webhooks, recommand_clients, recommand_webhooks,
};

pub fn routes(route: &mut Router) {
    // The deploy workflow requires this exact body from the public URL, so it holds the version and nothing else.
    route.get("/version", async || {
        Json(json!({ "version": env!("CARGO_PKG_VERSION") }))
    });
    // A page with a fault reports on every load, so each client gets its own small allowance.
    route
        .post("/csp-report", csp_reports::store)
        .middleware(Throttle::per_minute(30).bucket("csp-report"));
    // A webhook only queues a pull, which runs once per vereniging at a time; the allowance keeps
    // forged calls from spending the signature check without end.
    route
        .post("/webhooks/mollie/{connection}", mollie_webhooks::store)
        .middleware(Throttle::per_minute(120).bucket("mollie-webhook"));
    route
        .post("/webhooks/congressus/{token}", congressus_webhooks::store)
        .middleware(Throttle::per_minute(120).bucket("congressus-webhook"));
    route
        .post("/webhooks/ponto", ponto_webhooks::store)
        .middleware(Throttle::per_minute(120).bucket("ponto-webhook"));
    route
        .post("/webhooks/recommand/{connection}", recommand_webhooks::store)
        .middleware(Throttle::per_minute(120).bucket("recommand-webhook"));
    // NOTE: the path of `recommand::CLIENT_DOCUMENT`, OpenCash's client id at Recommand.
    route.get("/oauth/recommand/client.json", recommand_clients::show);
}
