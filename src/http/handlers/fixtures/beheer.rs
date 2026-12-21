// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The admin dashboard's pages with synthetic metadata, for the browser journeys: its sign-in runs
//! through Google, which a journey cannot reach.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use laravel::time::civil::Date;

use super::Variant;
use crate::http::handlers::admin::storage::{StorageQuery, listed as stored};
use crate::http::handlers::admin::verenigingen::{ListQuery, Listed, listed};
use crate::http::table::TableQuery;
use crate::models::{AdminDocumentStorage, VerenigingId, VerenigingStatus};

fn admin(variant: &Variant) -> Value {
    let role = if variant.role == "support" {
        "support"
    } else {
        "bestuur"
    };
    json!({ "email": "beheer@example.test", "role": role })
}

/// Shows every vereniging past its signup as the real list does: 64 synthetic ones
/// (`?state=empty` for none).
pub async fn index(
    Query(variant): Query<Variant>,
    Query(table): Query<TableQuery>,
    Query(query): Query<ListQuery>,
) -> laravel::Result<Page> {
    const KINDS: [&str; 8] = [
        "Studievereniging",
        "Studentenvereniging",
        "Dispuut",
        "Roeivereniging",
        "Debatvereniging",
        "Toneelvereniging",
        "Muziekvereniging",
        "Sportvereniging",
    ];
    let rows = if variant.state == "empty" {
        Vec::new()
    } else {
        (1..=64_i64)
            .map(|n| Listed {
                id: VerenigingId::from(n),
                name: format!(
                    "{} Voorbeeld {n}",
                    KINDS[usize::try_from(n).unwrap_or_default() % KINDS.len()]
                ),
                status: match n % 11 {
                    0 => VerenigingStatus::Suspended,
                    7 => VerenigingStatus::Rejected,
                    _ => VerenigingStatus::Active,
                },
                users: 2 + n % 23,
                journal_entries: n * 37 % 1500,
                documents: n * 13 % 400,
            })
            .collect()
    };
    let (rows, state) = listed(rows, &table, query)?;

    Ok(inertia::render(
        "Admin/Verenigingen",
        props! { base => "/admin", admin => admin(&variant), pendingCount => 2, logoCount => 1, rows, table => state },
    ))
}

/// Shows the review queue (`?state=empty` for an empty queue).
pub async fn aanmeldingen(Query(variant): Query<Variant>) -> Page {
    let pending = if variant.state == "empty" {
        json!([])
    } else {
        json!([
            { "id": 3, "name": "Studievereniging Voorbeeld", "status": "pending", "users": 2, "journal_entries": 0, "documents": 0, "leaving": false, "submitted_at": "2026-12-15T09:12:00Z", "kvk_number": "90000001", "kvk_check": "passed", "kvk_extract": "passed", "city": "Utrecht", "sign_in": "congressus", "email_domain": "sv-voorbeeld.example.org", "board_role": "penningmeester", "about": null, "link": null, "fast_lane": true, "kind": "studievereniging", "btw_plichtig": false, "held": false, "objection_received_on": null, "duplicate_of": null, "duplicate_name": null, "duplicate_on": null },
            { "id": 4, "name": "Dispuut Voorbeeld", "status": "pending", "users": 1, "journal_entries": 3, "documents": 1, "leaving": false, "submitted_at": "2026-12-15T16:40:00Z", "kvk_number": null, "kvk_check": "none", "kvk_extract": null, "city": "Groningen", "sign_in": "passkey", "email_domain": "example.org", "board_role": "voorzitter", "about": "Dispuut van 24 leden, informele vereniging.", "link": "https://dispuut.example.org", "fast_lane": false, "kind": "studentenvereniging", "btw_plichtig": false, "held": false, "objection_received_on": null, "duplicate_of": 1, "duplicate_name": "Studentenvereniging Voorbeeld", "duplicate_on": "address" },
        ])
    };

    inertia::render(
        "Admin/Aanmeldingen",
        props! {
            base => "/admin",
            admin => admin(&variant),
            pendingCount => pending.as_array().map_or(0, Vec::len),
            logoCount => 1,
            pending => pending,
            signupsOpen => true,
            questions => json!({ "4": "answered" }),
            kvkRequests => if variant.state == "empty" { json!([]) } else { json!([
                { "id": 7, "vereniging_id": 5, "name": "Dispuut Voorbeeld", "kvk_number": "90000002", "kvk_check": "passed", "registered_name": "Dispuut Voorbeeld", "registered_city": "Groningen", "requested_at": "2026-12-19T10:05:00Z", "fast_lane": true, "kvk_extract": "passed", "in_use": false },
                { "id": 8, "vereniging_id": 6, "name": "Roeivereniging Voorbeeld", "kvk_number": "90000003", "kvk_check": "inactive", "registered_name": "Roeivereniging De Voorbeeld", "registered_city": "Delft", "requested_at": "2026-12-20T08:30:00Z", "fast_lane": false, "kvk_extract": null, "in_use": true },
            ]) },
        },
    )
}

/// Shows the metadata of one vereniging, with the bestuur's decisions (`?role=support` without,
/// `?state=suspended` or `?state=rejected` for a suspended or a rejected one, `?state=staying` for
/// one that is not leaving, `?state=held` for one under a preservation order, `?state=bezwaar` for
/// a rejected one whose bezwaar runs, `?state=pending` for a signup waiting for review,
/// `?state=overname` for an open takeover request after its days to object).
pub async fn show(Query(variant): Query<Variant>) -> Page {
    if variant.state == "pending" {
        return inertia::render(
            "Admin/Vereniging",
            props! {
                base => "/admin",
                admin => admin(&variant),
                pendingCount => 2,
                logoCount => 1,
                vereniging => json!({ "id": 4, "name": "Dispuut Voorbeeld", "status": "pending", "users": 1, "journal_entries": 3, "documents": 1, "leaving": false, "submitted_at": "2026-12-15T16:40:00Z", "kvk_number": null, "kvk_check": "none", "kvk_extract": null, "city": "Groningen", "sign_in": "passkey", "email_domain": "example.org", "board_role": "voorzitter", "about": "Dispuut van 24 leden, informele vereniging.", "link": "https://dispuut.example.org", "fast_lane": false, "kind": "studentenvereniging", "btw_plichtig": false, "held": false, "objection_received_on": null, "duplicate_of": 1, "duplicate_name": "Studentenvereniging Voorbeeld", "duplicate_on": "address" }),
                takeover => Value::Null,
                questions => json!([
                    { "record_id": 7, "vereniging_id": 4, "created_at": "2026-12-16T10:05:00Z", "question": "Kunnen jullie een link sturen naar de statuten van het dispuut?", "answer": "De statuten staan op https://dispuut.example.org/statuten.", "answered_at": "2026-12-16T14:20:00Z" },
                ]),
                contact => json!({ "vereniging": 4, "name": "Sam Voorbeeld", "email": "voorzitter@example.org", "role_address": "bestuur@example.org" }),
            },
        );
    }
    inertia::render(
        "Admin/Vereniging",
        props! {
            base => "/admin",
            admin => admin(&variant),
            pendingCount => 2,
            logoCount => 1,
            vereniging => json!({ "id": 1, "name": "Studentenvereniging Voorbeeld", "status": match variant.state.as_str() { "suspended" => "suspended", "rejected" | "bezwaar" => "rejected", _ => "active" }, "users": 14, "journal_entries": 1204, "documents": 388, "leaving": variant.state != "staying", "submitted_at": null, "kvk_number": null, "kvk_check": null, "kvk_extract": null, "city": null, "sign_in": null, "email_domain": null, "board_role": null, "about": null, "link": null, "fast_lane": null, "kind": null, "btw_plichtig": null, "held": variant.state == "held", "objection_received_on": (variant.state == "bezwaar").then_some("2026-12-17"), "duplicate_of": null, "duplicate_name": null, "duplicate_on": null }),
            takeover => (variant.state == "overname").then(|| json!({ "id": 1, "vereniging_id": 1, "board_role": "voorzitter", "extract_signed_at": "2026-12-01T10:00:00Z", "requested_at": "2026-12-02T09:12:00Z", "objections_end": "2026-12-16T09:12:00Z", "objected_at": null, "approved_at": null, "refused_at": null, "invited_at": null })),
            questions => json!([]),
            contact => Value::Null,
        },
    )
}

/// Shows the queue of logos (`?state=empty` for none), whose images the fixture serves itself.
pub async fn logos(Query(variant): Query<Variant>) -> Page {
    let logos = if variant.state == "empty" {
        json!([])
    } else {
        json!([
            { "id": 1, "vereniging": 1, "name": "Studentenvereniging Voorbeeld", "uploadedAt": "2026-12-18T10:15:00Z" },
            { "id": 2, "vereniging": 2, "name": "Vereniging Voorbeeld", "uploadedAt": "2026-12-19T08:40:00Z" },
        ])
    };

    inertia::render(
        "Admin/Logos",
        props! {
            base => "/_fixtures/beheer",
            admin => admin(&variant),
            pendingCount => 2,
            logoCount => logos.as_array().map_or(0, Vec::len),
            logos => logos,
        },
    )
}

/// Shows the storage per vereniging and boekjaar (`?state=empty` for none): one row far above the
/// median and one outside every boekjaar.
pub async fn opslag(
    Query(variant): Query<Variant>,
    Query(table): Query<TableQuery>,
    Query(query): Query<StorageQuery>,
) -> laravel::Result<Page> {
    let date = |text: &str| text.parse::<Date>().ok();
    let row = |id: i64, name: &str, boekjaar: Option<(i64, &str, &str)>, documents: i64, stored_bytes: i64| {
        AdminDocumentStorage {
            vereniging_id: VerenigingId::from(id),
            name: name.to_owned(),
            boekjaar_id: boekjaar.map(|year| year.0),
            starts_on: boekjaar.and_then(|year| date(year.1)),
            ends_on: boekjaar.and_then(|year| date(year.2)),
            documents,
            stored_bytes,
        }
    };
    let rows = if variant.state == "empty" {
        Vec::new()
    } else {
        vec![
            row(
                1,
                "Studentenvereniging Voorbeeld",
                Some((11, "2026-09-01", "2027-08-31")),
                4210,
                2_480_000_000,
            ),
            row(
                1,
                "Studentenvereniging Voorbeeld",
                Some((10, "2025-09-01", "2026-08-31")),
                1004,
                381_200_000,
            ),
            row(
                2,
                "Vereniging Voorbeeld",
                Some((20, "2026-01-01", "2026-12-31")),
                388,
                142_600_000,
            ),
            row(2, "Vereniging Voorbeeld", None, 3, 910_000),
        ]
    };
    let (rows, state, median) = stored(rows, &table, query)?;

    Ok(inertia::render(
        "Admin/Opslag",
        props! {
            base => "/admin",
            admin => admin(&variant),
            pendingCount => 2,
            logoCount => 1,
            median => median,
            outlierTimes => AdminDocumentStorage::OUTLIER_TIMES_MEDIAN,
            rows,
            table => state,
        },
    ))
}

/// Serves a synthetic logo: a grey disc, encoded as an upload is.
pub async fn logo(Params(_): Params<i64>) -> laravel::Result<Response> {
    let disc = image::RgbaImage::from_fn(200, 200, |x, y| {
        let (dx, dy) = (f64::from(x) - 99.5, f64::from(y) - 99.5);
        if dx.hypot(dy) < 90.0 {
            image::Rgba([120, 120, 120, 255])
        } else {
            image::Rgba([0, 0, 0, 0])
        }
    });
    let mut png = Vec::new();
    disc.write_with_encoder(image::codecs::png::PngEncoder::new(&mut png))?;
    let webp = crate::models::vereniging_logo::reencode(&png)?;

    Ok(webp.with_header("content-type", "image/webp").into_response())
}
