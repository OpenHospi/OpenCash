// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! A user's own account: the profile, recovery codes, passkeys, appearance, sessions and connected
//! MCP clients.

use laravel::prelude::*;

use crate::http::handlers::{
    account_handovers, account_passkey_confirmations, account_passkeys, account_sessions, appearance, email_changes,
    issuer_links, issuer_reauthentications, mcp_grants, other_sessions, profiles, recovery_code_sets, recovery_codes,
    second_factor, sessions, sign_in, vereniging_switch_passkeys, vereniging_switches,
};
use crate::http::middleware::throttle_sign_in;

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/recovery-codes", recovery_codes::show);
    route.get("/account/passkeys", account_passkeys::index);
    route.get("/account/profiel", profiles::index);
    route.put("/account/profiel", profiles::update);
    route
        .post("/account/e-mail", email_changes::store)
        .middleware(throttle_sign_in);
    route.get("/account/herstelcodes", recovery_code_sets::index);
    route
        .post("/account/herstelcodes", recovery_code_sets::store)
        .middleware(throttle_sign_in);
    route.get("/account/weergave", appearance::index);
    route.get("/account/sessies", account_sessions::index);
    route.get("/account/apps", mcp_grants::index);
    route.delete("/mcp-grants/{grant}", mcp_grants::destroy);
    route
        .post("/account/passkeys", account_passkeys::store)
        .middleware(throttle_sign_in);
    route
        .post("/account/passkeys/confirmation", account_passkey_confirmations::store)
        .middleware(throttle_sign_in);
    route
        .post("/account/passkeys/issuer", issuer_reauthentications::store)
        .middleware(throttle_sign_in);
    route
        .post("/account/handover", account_handovers::store)
        .middleware(throttle_sign_in);
    route
        .post("/account/issuer", issuer_links::store)
        .middleware(throttle_sign_in);
    route.get("/sign-in/second-factor", second_factor::show);
    route
        .post("/sign-in/second-factor", second_factor::store)
        .middleware(throttle_sign_in);
    route.put("/account/passkeys/{passkey}", account_passkeys::update);
    route
        .delete("/account/passkeys/{passkey}", account_passkeys::destroy)
        .middleware(throttle_sign_in);
    route
        .post("/vereniging-switches", vereniging_switches::store)
        .middleware(throttle_sign_in);
    route.get("/vereniging-switches/passkey", vereniging_switch_passkeys::show);
    route
        .post("/vereniging-switches/passkey", vereniging_switch_passkeys::store)
        .middleware(throttle_sign_in);
    route.delete("/sign-in", sign_in::destroy);
    route.delete("/sessions", sessions::destroy);
    route.delete("/sessions/others", other_sessions::destroy);
}
