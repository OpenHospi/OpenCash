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

use crate::kvk::KvkCheck;
use crate::mail::{InvitationMail, Reopened, ReopenedMail, SignupCodeMail, TeamKvkExtractMail, TeamSignupMail};
use crate::models::Locale;
use crate::models::VerenigingKind;

/// Picks the reason of a refused passkey sign-in (`?reden=bevestigen`), by default that the
/// issuer no longer admits the member.
#[laravel::query]
pub struct RefusalQuery {
    #[default]
    reden: String,
}

/// Refuses a passkey sign-in of a member a proven domain let in the way the real sign-in does
/// (docs/ARCHITECTURE.md 4.4, #1350), back to the page the browser came from.
pub async fn geweigerd(Query(query): Query<RefusalQuery>) -> laravel::Result<Redirect> {
    if query.reden == "bevestigen" {
        laravel::validation::invalid!(credential => "issuerConfirm");
    }
    laravel::validation::invalid!(credential => "issuerWithdrawn");
}

/// Picks the page of the signup (`?stap=1` to `6`), a KvK number in use (`?kvk=bezet`), a
/// vereniging without KvK number (`?kvk=geen`) and a code that expired or ran out of attempts
/// (`?code=verlopen` or `geblokkeerd`).
#[laravel::query]
pub struct StepQuery {
    #[default = 1]
    stap: u8,
    #[default]
    kvk: String,
    #[default]
    code: String,
}

/// Shows a page of the signup of a new vereniging (docs/ARCHITECTURE.md 4.3) with the real
/// signup pages: the KvK number, the vereniging, the account, the code, the passkey and the
/// recovery codes.
pub async fn aanmelden(Query(query): Query<StepQuery>) -> laravel::Result<Page> {
    const EMAIL: &str = "penningmeester@example.org";
    let page = match query.stap.clamp(1, 6) {
        1 if query.kvk == "bezet" => inertia::render("Auth/Signup", props! { page => "inUse", step => 1 }),
        1 => inertia::render(
            "Auth/Signup",
            props! { page => "kvk", step => 1, kvk => None::<String> },
        ),
        2 => inertia::render(
            "Auth/Signup",
            props! {
                page => "vereniging",
                step => 2,
                found => (query.kvk != "geen").then(|| json!({ "number": "12345678", "name": "Studievereniging Voorbeeld", "city": "Utrecht" })),
                vereniging => None::<()>,
            },
        ),
        3 => inertia::render(
            "Auth/Signup",
            props! { page => "account", step => 3, account => None::<()>, accepting => true },
        ),
        4 => {
            let (attempts_left, expired, resend_in) = match query.code.as_str() {
                "verlopen" => (5, true, 0),
                "geblokkeerd" => (0, false, 0),
                _ => (5, false, 60),
            };
            inertia::render(
                "Auth/Signup",
                props! {
                    page => "code",
                    step => 3,
                    email => EMAIL,
                    code => json!({ "attemptsLeft": attempts_left, "expired": expired, "resendIn": resend_in }),
                },
            )
        }
        5 => inertia::render(
            "Auth/Signup",
            props! {
                page => "passkey",
                step => 3,
                options => json!({ "publicKey": {
                    "rp": { "name": "OpenCash", "id": "localhost" },
                    "user": { "id": "ZXhhbXBsZQ", "name": EMAIL, "displayName": "Pen Voorbeeld" },
                    "challenge": "Y2hhbGxlbmdl",
                    "pubKeyCredParams": [{ "type": "public-key", "alg": -7 }],
                    "authenticatorSelection": { "residentKey": "required", "userVerification": "required" },
                } }),
            },
        ),
        _ => inertia::render(
            "Auth/RecoveryCodes",
            props! {
                codes => ["K7M2Q9XW4T", "P3R8V6HN2C", "W9D4F7JL5B", "T2X6Z8QM3R", "H5N9C2VK7P", "B8L3W6TD4F", "Q4J7R2XN9M", "F6V3H8PC2W", "M9T5B4LK6X", "C2W8N7QJ3D"],
                vereniging => "Studievereniging Voorbeeld",
            },
        ),
    };

    Ok(page)
}

/// Shows the first page of a new board's takeover request (docs/ARCHITECTURE.md 4.3).
pub async fn overnemen() -> laravel::Result<Page> {
    Ok(inertia::render(
        "Auth/Takeover",
        props! { page => "applicant", applicant => None::<()> },
    ))
}

/// Picks the consent page of an MCP client (`?client=lokaal` for one with loopback redirects
/// only, `?probleem=off` and the other problems for a page that offers nothing, `?stap=passkey` or
/// `?stap=issuer` for the fresh sign-in of a session signed in long ago).
#[laravel::query]
pub struct ConsentQuery {
    client: Option<String>,
    probleem: Option<String>,
    stap: Option<String>,
}

/// Shows the consent page where a user lets an MCP client act for them (docs/ARCHITECTURE.md 4.15).
pub async fn koppelen(Query(query): Query<ConsentQuery>) -> laravel::Result<Page> {
    let vereniging = "Studievereniging Voorbeeld";
    if let Some(problem) = query.probleem {
        return Ok(inertia::render(
            "Auth/OAuthConsent",
            props! { problem => problem, vereniging => vereniging },
        ));
    }
    let local = query.client.as_deref() == Some("lokaal");
    Ok(inertia::render(
        "Auth/OAuthConsent",
        props! {
            problem => None::<&str>,
            vereniging => vereniging,
            client => json!({
                "name": if local { "Voorbeeld Desktop" } else { "Voorbeeld Assistent" },
                "host": "client.example.org",
            }),
            redirectHost => if local { "127.0.0.1" } else { "client.example.org" },
            localOnly => local,
            scopes => ["declaraties", "boekhouding:lezen", "boekhouding:schrijven"],
            confirm => (query.stap.as_deref() == Some("passkey")).then(|| json!({
                "publicKey": { "challenge": "c3ludGhldGlj", "rpId": "localhost", "allowCredentials": [], "userVerification": "required" },
            })),
            signInAgain => query.stap.as_deref() == Some("issuer"),
        },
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
