// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::http::{Middleware, Next, Request, Response};
use laravel::view;

/// Where a browser reports a violation (`csp_reports::store`).
const REPORTS: &str = "/api/csp-report";

/// Sends a Content-Security-Policy with a nonce made for each request on every response that sets
/// none of its own.
// NOTE: ASVS 5.0 3.4.3, 3.4.6 and 3.4.7: object-src and base-uri 'none', scripts by nonce only,
// frame-ancestors and a report location on every response; laravel-rust 0.4 templates.md.
pub struct ContentSecurityPolicy {
    /// `content-security-policy`; in debug mode `content-security-policy-report-only`, so the
    /// browser only reports what it would block from Vite's development server.
    pub header: &'static str,
}

impl Middleware for ContentSecurityPolicy {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let nonce = laravel::str::random(32);
        view::use_csp_nonce(&nonce);
        let mut response = next.run(request).await;
        if !response.headers().contains_key(self.header) {
            // Styles stay inline-capable: React, Base UI and Inertia's progress bar set them at run
            // time. The browser's Sentry client reports to the EU region only. Violations go to the
            // app's own endpoint: report-to for current browsers, report-uri for the rest.
            let policy = format!(
                "default-src 'self'; script-src 'nonce-{nonce}' 'strict-dynamic'; \
                 style-src 'self' 'unsafe-inline'; connect-src 'self' https://*.ingest.de.sentry.io; \
                 object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'; \
                 report-to csp; report-uri {REPORTS}"
            );
            response = response
                .with_header(self.header, policy)
                .with_header("reporting-endpoints", format!("csp=\"{REPORTS}\""));
        }
        Ok(response)
    }
}
