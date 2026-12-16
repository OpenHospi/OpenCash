// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! Pages with synthetic data for the browser journeys (tests/e2e). Their pages under `Fixtures/`
//! exist only in a `vp build --mode e2e` build, so any environment but `local` answers 404.

use laravel::inertia::{self, Page, props};
use serde_json::{Value, json};

fn local_only() -> laravel::Result<()> {
    if laravel::config().app.env.is_local() {
        Ok(())
    } else {
        Err(laravel::abort(404))
    }
}

fn shell() -> Value {
    json!({
        "vereniging": "Studievereniging Voorbeeld",
        "user": { "name": "Sam de Penningmeester", "email": "penningmeester@example.org" },
        "navigation": [
            { "href": "/_fixtures/components", "page": "boekingen" },
            { "href": "/_fixtures/home", "page": "grootboek" },
            { "href": "/_fixtures/commissies", "page": "commissies" },
            { "href": "/_fixtures/rekeningschema", "page": "rekeningschema" },
            { "href": "/_fixtures/boekjaren", "page": "boekjaren" },
        ],
    })
}

/// Renders every shared component once.
pub async fn components() -> laravel::Result<Page> {
    local_only()?;
    Ok(inertia::render(
        "Fixtures/Components",
        props! {
            shell => shell(),
            accounts => json!([
                { "value": 1, "label": "1000 Kas" },
                { "value": 2, "label": "1100 Bank" },
                { "value": 3, "label": "4000 Drukwerk" },
                { "value": 4, "label": "8000 Contributie" },
            ]),
        },
    ))
}

/// Renders the home page's look with synthetic figures.
pub async fn home() -> laravel::Result<Page> {
    local_only()?;
    Ok(inertia::render("Fixtures/Home", props! { shell => shell() }))
}

/// Renders the sign-in page, which has no route of its own until sign-in is built.
pub async fn sign_in() -> laravel::Result<Page> {
    local_only()?;
    Ok(inertia::render("Auth/SignIn", ()))
}
