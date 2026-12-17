// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::prelude::*;
use sentry::protocol::{Event, Level};
use serde_json::Value;

// NOTE: ASVS 5.0 3.4.7: the policy names this location to report violations. A report holds the
// page's address with its query string, which can carry a search term or an amount, so the log
// and the Sentry summary keep only the directive and the blocked origin.
/// Logs each Content-Security-Policy violation a browser reports, in the `report-uri` format
/// (`application/csp-report`) or the Reporting API's (`application/reports+json`), and sends its
/// summary to Sentry.
pub async fn store(request: Request) -> laravel::Result<StatusCode> {
    let body = request.content().or_abort(400)?;
    let reports: Value = serde_json::from_slice(body).ok().or_abort(400)?;
    let reports = match reports {
        Value::Array(reports) => reports
            .into_iter()
            .filter_map(|report| report.get("body").cloned())
            .collect(),
        report => report.get("csp-report").cloned().into_iter().collect::<Vec<_>>(),
    };
    for report in &reports {
        let field = |names: [&str; 2]| names.iter().find_map(|name| report.get(name)?.as_str()).unwrap_or("");
        let directive = directive(field(["effectiveDirective", "effective-directive"]));
        let blocked = blocked(field(["blockedURL", "blocked-uri"]));
        tracing::warn!(
            directive,
            blocked,
            "a browser reported a Content-Security-Policy violation"
        );
        sentry::capture_event(Event {
            level: Level::Warning,
            message: Some("Content-Security-Policy violation".to_owned()),
            fingerprint: vec![
                "csp-violation".into(),
                directive.to_owned().into(),
                blocked.clone().into(),
            ]
            .into(),
            tags: [
                ("csp.directive".to_owned(), directive.to_owned()),
                ("csp.blocked".to_owned(), blocked),
            ]
            .into(),
            ..Event::default()
        });
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Keeps a directive name as it is, and anything else as `other`.
fn directive(name: &str) -> &str {
    let known =
        !name.is_empty() && name.len() <= 32 && name.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-');
    if known { name } else { "other" }
}

/// Reduces a blocked URL to its scheme and host, without user name, path or query; a keyword such
/// as `inline` or `eval` stays as it is.
fn blocked(url: &str) -> String {
    if let Some((scheme, rest)) = url.split_once("://") {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = authority.rsplit('@').next().unwrap_or("");
        return format!("{}://{host}", scheme.to_ascii_lowercase());
    }
    match url {
        "inline" | "eval" | "wasm-eval" | "data" | "blob" | "self" | "trusted-types-policy" | "trusted-types-sink" => {
            url.to_owned()
        }
        _ => "other".to_owned(),
    }
}
