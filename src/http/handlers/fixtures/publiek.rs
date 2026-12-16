// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

//! The pages outside a vereniging: signing up, a new board taking over, the admin dashboard of
//! the OpenCash team, and the layout of every e-mail.

use laravel::inertia::{Page, props};
use laravel::prelude::*;
use laravel::view::Html;
use serde_json::json;

use super::{Variant, render};

/// Picks the step of the signup (`?stap=2`), a vereniging without KvK number (`?kvk=geen`) and a
/// refused code (`?code=fout`, `verlopen` or `geblokkeerd`).
#[laravel::query]
pub struct StepQuery {
    #[default = 1]
    stap: u8,
    #[default]
    kvk: String,
    #[default]
    code: String,
}

/// Shows a step of the signup of a new vereniging (docs/ARCHITECTURE.md 4.3).
pub async fn aanmelden(Query(query): Query<StepQuery>) -> laravel::Result<Page> {
    render(
        "Fixtures/Public/Aanmelden",
        props! {
            step => query.stap.clamp(1, 8),
            "recoveryCodes" => ["K7M2Q9XW4T", "P3R8V6HN2C", "W9D4F7JL5B", "T2X6Z8QM3R", "H5N9C2VK7P", "B8L3W6TD4F", "Q4J7R2XN9M", "F6V3H8PC2W", "M9T5B4LK6X", "C2W8N7QJ3D"],
            "noKvk" => query.kvk == "geen",
            roles => ["Voorzitter", "Secretaris", "Penningmeester", "Algemeen bestuurslid"],
            email => "penningmeester@example.org",
            code => match query.code.as_str() {
                "fout" => json!({ "error": "wrong", "attemptsLeft": 2, "resendIn": 42 }),
                "verlopen" => json!({ "error": "expired", "attemptsLeft": 5, "resendIn": 0 }),
                "geblokkeerd" => json!({ "error": "blocked", "attemptsLeft": 0, "resendIn": 0 }),
                _ => json!({ "error": null, "attemptsLeft": 5, "resendIn": 60 }),
            },
        },
    )
}

/// Shows how a new board claims the administration (docs/ARCHITECTURE.md 4.3).
pub async fn overnemen() -> laravel::Result<Page> {
    render(
        "Fixtures/Public/Overnemen",
        props! { vereniging => "Studievereniging Voorbeeld" },
    )
}

/// Shows the admin dashboard: the review queue with metadata only, and the appeals. It has its
/// own frame and never reads a vereniging's books (docs/ARCHITECTURE.md 4.1, 4.3).
pub async fn admin(Query(variant): Query<Variant>) -> laravel::Result<Page> {
    render(
        "Fixtures/Public/Admin",
        props! {
            tab => if variant.state == "bezwaren" { "bezwaren" } else { "aanmeldingen" },
            queue => json!([
                { "id": "a1", "name": "Studievereniging Voorbeeld", "city": "Utrecht", "kvk": "ok", "login": "Congressus", "domain": "svvoorbeeld.example.org", "role": "Penningmeester", "secondBoard": true, "dpa": "S. de Penningmeester, R. de Voorzitter", "submitted": "2026-12-15T10:12:00Z", "fast": true },
                { "id": "a2", "name": "Dispuut Voorbeeld", "city": "Groningen", "kvk": "none", "login": "Passkey", "domain": "example.org", "role": "Voorzitter", "secondBoard": false, "dpa": "K. Voorbeeld", "submitted": "2026-12-15T16:40:00Z", "fast": false, "about": "Dispuut van 24 leden, informele vereniging.", "link": "https://dispuut.example.org" },
                { "id": "a3", "name": "Studentenvereniging Voorbeeld", "city": "Leiden", "kvk": "claim", "login": "Google Workspace", "domain": "svl.example.org", "role": "Secretaris", "secondBoard": true, "dpa": "M. Voorbeeld", "submitted": "2026-12-16T08:05:00Z", "fast": false, "applicant": "M. Voorbeeld" },
            ]),
            appeals => json!([
                { "id": "b1", "name": "Vereniging Voorbeeld", "reason": "notVereniging", "decided": "2026-12-01", "by": "Beheerder A", "note": "Statuten tonen een vereniging." },
            ]),
        },
    )
}

/// Picks the e-mail: the invitation (the default) or the signup code (`?soort=code`).
#[laravel::query]
pub struct MailQuery {
    #[default]
    soort: String,
}

/// Renders the one layout of every e-mail as the HTML a mail client receives (#172). The text is
/// fixed synthetic content; nothing in it comes from a request.
pub async fn mail(Query(query): Query<MailQuery>) -> laravel::Result<Html> {
    if !laravel::config().app.env.is_local() {
        return Err(laravel::abort(404));
    }
    Ok(Html::raw(if query.soort == "code" {
        include_str!("../../../../resources/fixtures/mail-code.html")
    } else {
        include_str!("../../../../resources/fixtures/mail.html")
    }))
}
