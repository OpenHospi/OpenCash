// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! Pages with synthetic data for the browser journeys (tests/e2e). Their pages under `Fixtures/`
//! exist only in a `vp build --mode e2e` build, so any environment but `local` answers 404.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Deserialize;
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
            { "href": "/_fixtures/home", "page": "overzicht" },
            { "href": "/_fixtures/components", "page": "boekingen" },
            { "href": "/_fixtures/grootboek", "page": "grootboek" },
            { "href": "/_fixtures/commissies", "page": "commissies" },
            { "href": "/_fixtures/rekeningschema", "page": "rekeningschema" },
            { "href": "/_fixtures/boekjaren", "page": "boekjaren" },
        ],
    })
}

/// Chooses the length of the account numbers: 4, 5 or 6 digits (docs/ARCHITECTURE.md 4.8).
#[laravel::query]
pub struct ComponentsQuery {
    #[default = 4]
    digits: usize,
}

/// A row of the default chart of accounts.
#[derive(Deserialize)]
struct DefaultAccount {
    #[serde(rename = "Nummer")]
    number: String,
    #[serde(rename = "Naam (NL)")]
    name: String,
    #[serde(rename = "Standaard aan")]
    on: String,
}

/// Lists the default chart's enabled accounts, numbered with `digits` digits, and one commissie's kas.
fn accounts(digits: usize) -> laravel::Result<Vec<Value>> {
    let chart = include_str!("../../../docs/research/default-chart-of-accounts.csv");
    let mut accounts = Vec::new();
    for (id, row) in csv::Reader::from_reader(chart.as_bytes())
        .into_deserialize::<DefaultAccount>()
        .enumerate()
    {
        let row = row?;
        if row.on == "ja" {
            accounts.push(json!({ "value": id + 1, "number": format!("{:0<digits$}", row.number), "name": row.name }));
        }
    }
    accounts.push(json!({
        "value": 1000,
        "number": format!("{:0<digits$}", "1010"),
        "name": "Kas Almanakcommissie",
        "commissie": "Almanakcommissie",
    }));
    accounts.sort_by(|a, b| a["number"].as_str().cmp(&b["number"].as_str()));
    Ok(accounts)
}

/// Renders every shared component once.
pub async fn components(Query(query): Query<ComponentsQuery>) -> laravel::Result<Page> {
    local_only()?;
    Ok(inertia::render(
        "Fixtures/Components",
        props! {
            shell => shell(),
            accounts => accounts(query.digits)?,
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
