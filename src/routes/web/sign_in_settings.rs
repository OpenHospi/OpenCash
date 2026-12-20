// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The vereniging's sign-in settings.

use laravel::prelude::*;

use crate::http::handlers::{iban_prefill, sign_in_domain_members, sign_in_domains, sign_in_settings};

/// Registers the routes of this area.
pub fn routes(route: &mut Router) {
    route.get("/settings/sign-in", sign_in_settings::index);
    route.put("/settings/sign-in/issuer", sign_in_settings::update);
    route.delete("/settings/sign-in/issuer", sign_in_settings::destroy);
    route.put("/settings/sign-in/iban-prefill", iban_prefill::update);
    route.post("/settings/sign-in/domains", sign_in_domains::store);
    route.put("/settings/sign-in/domains/{domain}", sign_in_domains::update);
    route.delete("/settings/sign-in/domains/{domain}", sign_in_domains::destroy);
    route.put(
        "/settings/sign-in/domains/{domain}/members",
        sign_in_domain_members::update,
    );
}
