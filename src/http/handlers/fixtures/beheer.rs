// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The admin dashboard's pages with synthetic metadata, for the browser journeys: its sign-in runs
//! through Google, which a journey cannot reach.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::Variant;

fn admin(variant: &Variant) -> Value {
    let role = if variant.role == "support" {
        "support"
    } else {
        "bestuur"
    };
    json!({ "email": "beheer@example.test", "role": role })
}

/// Shows the review queue and the other verenigingen (`?state=empty` for an empty queue).
pub async fn index(Query(variant): Query<Variant>) -> Page {
    let pending = if variant.state == "empty" {
        json!([])
    } else {
        json!([
            { "id": 3, "name": "Studievereniging Voorbeeld", "slug": "sv-voorbeeld", "status": "pending", "users": 2, "journal_entries": 0, "documents": 0, "leaving": false },
            { "id": 4, "name": "Dispuut Voorbeeld", "slug": "dispuut-voorbeeld", "status": "pending", "users": 1, "journal_entries": 3, "documents": 1, "leaving": false },
        ])
    };

    inertia::render(
        "Admin/Verenigingen",
        props! {
            base => "/admin",
            admin => admin(&variant),
            pending => pending,
            others => json!([
                { "id": 1, "name": "Studentenvereniging Voorbeeld", "slug": "svv", "status": "active", "users": 14, "journal_entries": 1204, "documents": 388, "leaving": true },
                { "id": 2, "name": "Vereniging Voorbeeld", "slug": "vv", "status": "suspended", "users": 3, "journal_entries": 41, "documents": 9, "leaving": false },
            ]),
        },
    )
}

/// Shows the metadata of one vereniging, with the bestuur's decisions (`?role=support` without,
/// `?state=suspended` or `?state=rejected` for a suspended or a rejected one, `?state=staying` for
/// one that is not leaving).
pub async fn show(Query(variant): Query<Variant>) -> Page {
    inertia::render(
        "Admin/Vereniging",
        props! {
            base => "/admin",
            admin => admin(&variant),
            vereniging => json!({ "id": 1, "name": "Studentenvereniging Voorbeeld", "slug": "svv", "status": match variant.state.as_str() { "suspended" => "suspended", "rejected" => "rejected", _ => "active" }, "users": 14, "journal_entries": 1204, "documents": 388, "leaving": variant.state != "staying" }),
            deletionStartedAt => if variant.state == "deleting" { json!("2026-12-17T10:00:00Z") } else { Value::Null },
        },
    )
}
