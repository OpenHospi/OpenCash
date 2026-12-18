// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::handlers::language::Locale;
use app::models::{InvitationMail, ReopenedMail};
use laravel::mail::{self, Email};
use laravel::testing::prelude::*;
use serde_json::Value;

const ENROL: &str = "http://localhost/v/svvoorbeeld/invitations/7?expires=1&signature=a";
const SIGN_IN: &str = "http://localhost/v/svvoorbeeld";

fn invitation(locale: Locale) -> Email {
    mail::render(InvitationMail::new(locale, ENROL.to_owned(), SIGN_IN.to_owned()).unwrap()).unwrap()
}

fn parts(email: &Email) -> (String, String) {
    (
        email.html().unwrap_or_default().to_owned(),
        email.text().unwrap_or_default().to_owned(),
    )
}

/// The `href` of the button in the HTML part.
fn button_link(html: &str) -> String {
    let button = html.find(r#"class="button button-primary""#).expect("a button");
    let start = html[..button].rfind(r#"href=""#).expect("its link") + r#"href=""#.len();
    let end = start + html[start..].find('"').expect("the end of the link");
    html[start..end].replace("&amp;", "&")
}

#[laravel::test]
async fn the_invitation_holds_one_link_in_both_parts_in_dutch_and_english(_app: Application) {
    for (locale, lang, subject, title, button) in [
        (
            Locale::Nl,
            "nl",
            "Je bent uitgenodigd in OpenCash",
            "Je bent uitgenodigd",
            "Passkey aanmaken",
        ),
        (
            Locale::En,
            "en",
            "You are invited to OpenCash",
            "You are invited",
            "Create passkey",
        ),
    ] {
        let email = invitation(locale);
        let (html, text) = parts(&email);
        assert_eq!(email.subject(), subject);
        assert!(html.contains(&format!(r#"<html lang="{lang}">"#)), "{html}");
        assert!(html.contains(&format!("<h1>{title}</h1>")), "{html}");
        assert!(text.contains(title) && text.contains("24"), "{text}");
        assert_eq!(button_link(&html), ENROL);
        assert!(text.contains(&format!("{button}: {ENROL}")), "{text}");
        assert!(html.contains(&format!(r#"href="{SIGN_IN}""#)) && text.contains(SIGN_IN));
        assert!(html.contains("mailto:support@opencash.nl") && text.contains("support@opencash.nl"));
    }
}

#[laravel::test]
async fn the_invitation_holds_no_address_but_the_support_address(_app: Application) {
    let (html, text) = parts(&invitation(Locale::Nl));
    for part in [&html, &text] {
        let addresses: Vec<&str> = part
            .split(|c: char| c.is_whitespace() || "<>\"':".contains(c))
            // An address has a local part; `@media` in the style sheet has none.
            .filter(|word| word.contains('@') && !word.starts_with('@'))
            .collect();
        assert!(
            addresses.iter().all(|address| *address == "support@opencash.nl"),
            "{addresses:?}"
        );
    }
}

// NOTE: #608: a notice links to its item, as a button and as text under it.
#[laravel::test]
async fn the_reopened_notice_links_to_the_boekjaren_in_dutch_and_english(_app: Application) {
    const LINK: &str = "http://localhost/settings/boekjaren";
    for (locale, subject, line) in [
        (
            Locale::Nl,
            "Er staat iets voor je klaar in OpenCash",
            "Een boekjaar is heropend.",
        ),
        (
            Locale::En,
            "Something is waiting for you in OpenCash",
            "A financial year was reopened.",
        ),
    ] {
        let email = mail::render(ReopenedMail::new(locale, LINK.to_owned()).unwrap()).unwrap();
        let (html, text) = parts(&email);
        assert_eq!(email.subject(), subject);
        assert!(html.contains(line) && text.contains(line), "{text}");
        assert_eq!(button_link(&html), LINK);
        assert!(
            html.contains(&format!(r#"<a href="{LINK}">{LINK}</a>"#)),
            "the link as text: {html}"
        );
        assert!(text.contains(LINK), "{text}");
    }
}

/// The keys of a JSON object, with the path of every nested key.
fn keys(value: &Value, prefix: &str) -> Vec<String> {
    let Value::Object(map) = value else {
        return vec![prefix.to_owned()];
    };
    let mut keys: Vec<String> = map
        .iter()
        .flat_map(|(key, value)| keys(value, &format!("{prefix}.{key}")))
        .collect();
    keys.sort();
    keys
}

#[test]
fn every_mail_string_exists_in_dutch_and_english() {
    let nl: Value = serde_json::from_str(include_str!("../../lang/nl/mail.json")).unwrap();
    let en: Value = serde_json::from_str(include_str!("../../lang/en/mail.json")).unwrap();
    assert_eq!(keys(&nl, ""), keys(&en, ""));
}
