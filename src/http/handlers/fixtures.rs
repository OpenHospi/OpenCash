// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::inertia::{self, Page, props};
use serde_json::json;

/// Renders every shared component once for the browser journeys, with synthetic data.
///
/// The page exists only in a `vp build --mode e2e` build, so any environment but `local` answers 404.
pub async fn show() -> laravel::Result<Page> {
    if !laravel::config().app.env.is_local() {
        return Err(laravel::abort(404));
    }
    Ok(inertia::render(
        "Fixtures/Components",
        props! {
            shell => json!({
                "vereniging": "Studievereniging Voorbeeld",
                "user": "Penningmeester",
                "navigation": [
                    { "href": "/_fixtures/components", "page": "boekingen" },
                    { "href": "/_fixtures/grootboek", "page": "grootboek" },
                    { "href": "/_fixtures/commissies", "page": "commissies" },
                ],
            }),
            accounts => json!([
                { "value": 1, "label": "1000 Kas" },
                { "value": 2, "label": "1100 Bank" },
                { "value": 3, "label": "4000 Drukwerk" },
                { "value": 4, "label": "8000 Contributie" },
            ]),
        },
    ))
}
