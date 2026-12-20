// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The integrations with Congressus, Mollie, Ponto and Recommand, and the MCP-koppeling.

use laravel::prelude::*;

use crate::http::handlers::{
    congressus_keys, congressus_members, congressus_syncs, integrations, mcp_switches, mollie_authorizations,
    mollie_automatics, mollie_congressus_profiles, mollie_connections, mollie_openings, mollie_starts,
    mollie_webhook_subscriptions, ponto_authorizations, ponto_connections, ponto_reads, ponto_reauthorizations,
    ponto_starts, recommand_authorizations, recommand_connections, recommand_fetches,
};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/settings/koppelingen", integrations::index);
    route.get("/settings/koppelingen/{integration}", integrations::show);
    route.post("/integrations/congressus", congressus_keys::store);
    route.delete("/integrations/congressus", congressus_keys::destroy);
    route.post("/integrations/congressus/sync", congressus_syncs::store);
    route.put("/integrations/congressus/members", congressus_members::update);
    route.post("/integrations/mcp", mcp_switches::store);
    route.delete("/integrations/mcp", mcp_switches::destroy);
    route.post("/integrations/mollie", mollie_connections::store);
    route.delete("/integrations/mollie", mollie_connections::destroy);
    route.get("/integrations/mollie/callback", mollie_authorizations::show);
    route.post("/integrations/mollie/start", mollie_starts::store);
    route.post("/integrations/mollie/congressus", mollie_congressus_profiles::store);
    route.post("/integrations/mollie/opening", mollie_openings::store);
    route.post("/integrations/mollie/automatic", mollie_automatics::store);
    route.post("/integrations/mollie/webhook", mollie_webhook_subscriptions::store);
    route.post("/integrations/ponto", ponto_connections::store);
    route.delete("/integrations/ponto", ponto_connections::destroy);
    route.get("/integrations/ponto/callback", ponto_authorizations::show);
    route.post("/integrations/ponto/read", ponto_reads::store);
    route.put("/integrations/ponto/accounts/{account}/start", ponto_starts::update);
    route.post(
        "/integrations/ponto/accounts/{account}/reauthorization",
        ponto_reauthorizations::store,
    );
    route.post("/integrations/recommand", recommand_connections::store);
    route.delete("/integrations/recommand", recommand_connections::destroy);
    route.get("/integrations/recommand/callback", recommand_authorizations::show);
    route.post("/integrations/recommand/fetch", recommand_fetches::store);
}
