// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The public site and the answers every page shares.

use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::{current_session, language, site, vereniging_logos};
use crate::http::middleware::{HandleInertiaRequests, scope_to_vereniging};

/// Registers the public site's pages.
pub fn routes(route: &mut Router) {
    route.get("/functies", site::features);
    route.get("/prijzen", site::pricing);
    route.get("/veiligheid", site::security);
    route.get("/over", site::about);
    route.get("/contact", site::contact);
    route.get("/juridisch/{document}", site::legal);
    // Plain text and XML for crawlers and researchers, and the approved logos of the sign-in list,
    // outside the vereniging's scope.
    route
        .without_middleware::<scope_to_vereniging>()
        .without_middleware::<inertia::Adapter<HandleInertiaRequests>>()
        .group(|route| {
            route.get("/sitemap.xml", site::sitemap);
            route.get("/robots.txt", site::robots);
        });
}

/// Registers the answers both hosts give: the language, the session's time left, the approved logos
/// of the sign-in list and `security.txt`.
pub fn shared(route: &mut Router) {
    route.put("/language", language::update);
    // An answer of no page: it renews no session and shares no props.
    route
        .get("/session", current_session::show)
        .without_middleware::<scope_to_vereniging>()
        .without_middleware::<inertia::Adapter<HandleInertiaRequests>>();
    route
        .without_middleware::<scope_to_vereniging>()
        .without_middleware::<inertia::Adapter<HandleInertiaRequests>>()
        .group(|route| {
            route.get("/.well-known/security.txt", site::security_txt);
            route.get("/logos/{vereniging}/{logo}", vereniging_logos::public);
        });
}

/// Registers the landing page, which a signed-in user does not see.
pub fn landing(route: &mut Router) {
    route.get("/", site::home);
}
