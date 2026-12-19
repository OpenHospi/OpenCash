// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The pages outside a vereniging: signing up, a new board taking over, the admin dashboard of
//! the OpenCash team, and every e-mail.

use laravel::inertia::{self, Page, props};
use laravel::mail::{self, Email};
use laravel::prelude::*;
use laravel::time::civil::date;
use laravel::url;
use serde_json::json;

use crate::http::handlers::language::Locale;
use crate::kvk::KvkCheck;
use crate::models::{
    InvitationMail, Reopened, ReopenedMail, SignupCodeMail, TeamKvkExtractMail, TeamSignupMail, VerenigingKind,
};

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
    Ok(inertia::render(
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
    ))
}

/// Shows how a new board claims the administration (docs/ARCHITECTURE.md 4.3).
pub async fn overnemen() -> laravel::Result<Page> {
    Ok(inertia::render(
        "Fixtures/Public/Overnemen",
        props! { vereniging => "Studievereniging Voorbeeld" },
    ))
}

/// Picks the language of an e-mail (`?lang=en`); Dutch is the default.
#[laravel::query]
pub struct MailQuery {
    #[default]
    lang: Locale,
}

/// Renders an e-mail as the HTML a mail client receives, with synthetic data: `uitnodiging`,
/// `boekjaar-heropend`, the signup `code` (#172), the team's notice of an `aanmelding` (#722) or of
/// a passed `kvk-uittreksel` (#726).
pub async fn mail(Params(name): Params<String>, Query(query): Query<MailQuery>) -> laravel::Result<Email> {
    let (locale, vereniging) = (query.lang, "Studievereniging Voorbeeld");
    match name.as_str() {
        "uitnodiging" => mail::render(InvitationMail::new(
            locale,
            "Noor",
            vereniging,
            url::to("/invitations/1?vereniging=1&invitation=1&signature=voorbeeld"),
            url::to("/sign-in"),
        )?),
        "boekjaar-heropend" => mail::render(ReopenedMail::new(
            locale,
            Reopened {
                vereniging,
                starts_on: date(2025, 9, 1),
                ends_on: date(2026, 8, 31),
                actor: "Sam de Penningmeester",
                reason: "Late bon van de feestcommissie".to_owned(),
            },
            url::to("/settings/boekjaren"),
        )?),
        "code" => mail::render(SignupCodeMail::new(
            locale,
            "482913",
            date(2026, 12, 15)
                .at(10, 12, 0, 0)
                .in_tz("Europe/Amsterdam")?
                .timestamp(),
        )?),
        "aanmelding" => mail::render(TeamSignupMail::new(
            locale,
            vereniging,
            "Utrecht",
            Some(VerenigingKind::Studievereniging),
            KvkCheck::Passed,
            url::to("/admin/verenigingen/3"),
        )?),
        "kvk-uittreksel" => mail::render(TeamKvkExtractMail::new(
            locale,
            vereniging,
            "Utrecht",
            url::to("/admin/verenigingen/3"),
        )?),
        _ => Err(laravel::abort(404)),
    }
}
