// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use app::http::handlers::language::Locale;
use app::models::{InvitationMail, Reopened, ReopenedMail};
use laravel::mail::{self, Email};
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::Value;

const ENROL: &str = "http://localhost/v/svvoorbeeld/invitations/7?expires=1&signature=a";
const SIGN_IN: &str = "http://localhost/v/svvoorbeeld";

fn invitation(locale: Locale, vereniging: &str) -> Email {
    mail::render(InvitationMail::new(locale, "Noor", vereniging, ENROL.to_owned(), SIGN_IN.to_owned()).unwrap())
        .unwrap()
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
            "Je account bij Studievereniging Voorbeeld in OpenCash",
            "Je bent uitgenodigd",
            "Passkey aanmaken",
        ),
        (
            Locale::En,
            "en",
            "Your account at Studievereniging Voorbeeld in OpenCash",
            "You are invited",
            "Create passkey",
        ),
    ] {
        let email = invitation(locale, "Studievereniging Voorbeeld");
        let (html, text) = parts(&email);
        assert_eq!(email.subject(), subject);
        assert!(html.contains(&format!(r#"<html lang="{lang}">"#)), "{html}");
        assert!(html.contains(&format!("<h1>{title}</h1>")), "{html}");
        assert!(
            text.contains(title) && text.contains("Noor") && text.contains("24"),
            "{text}"
        );
        assert_eq!(button_link(&html), ENROL);
        assert!(text.contains(&format!("{button}: {ENROL}")), "{text}");
        assert!(html.contains(&format!(r#"href="{SIGN_IN}""#)) && text.contains(SIGN_IN));
        assert!(html.contains("mailto:support@opencash.nl") && text.contains("support@opencash.nl"));
    }
}

#[laravel::test]
async fn the_invitation_holds_no_personal_data_but_the_recipients_name(_app: Application) {
    let (html, text) = parts(&invitation(Locale::Nl, "Studievereniging Voorbeeld"));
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

#[laravel::test]
async fn a_mail_shows_the_name_of_the_vereniging_as_text(_app: Application) {
    let (html, text) = parts(&invitation(Locale::Nl, "<b>Voorbeeld</b>"));
    assert!(!html.contains("<b>Voorbeeld</b>"), "{html}");
    assert!(html.contains("&lt;b&gt;Voorbeeld&lt;/b&gt;"), "{html}");
    assert!(text.contains("<b>Voorbeeld</b>"), "{text}");
}

#[laravel::test]
async fn the_reopened_notice_names_the_boekjaar_who_reopened_it_and_why(_app: Application) {
    for (locale, subject, line) in [
        (
            Locale::Nl,
            "Boekjaar 2025-09-01 tot en met 2026-08-31 is heropend",
            "Sam heeft het boekjaar 2025-09-01 tot en met 2026-08-31 heropend.",
        ),
        (
            Locale::En,
            "Financial year 2025-09-01 to 2026-08-31 has been reopened",
            "Sam reopened the financial year 2025-09-01 to 2026-08-31.",
        ),
    ] {
        let notice = ReopenedMail::new(
            locale,
            Reopened {
                vereniging: "Studievereniging Voorbeeld",
                starts_on: date(2025, 9, 1),
                ends_on: date(2026, 8, 31),
                actor: "Sam",
                reason: "Late bon van de feestcommissie".to_owned(),
            },
            "http://localhost/settings/boekjaren".to_owned(),
        )
        .unwrap();
        let email = mail::render(notice).unwrap();
        let (html, text) = parts(&email);
        assert_eq!(email.subject(), subject);
        for part in [&html, &text] {
            assert!(part.contains(line), "{part}");
            assert!(part.contains("Late bon van de feestcommissie"), "{part}");
            assert!(part.contains("Studievereniging Voorbeeld"), "{part}");
        }
        assert!(
            html.contains(r#"href="http://localhost/settings/boekjaren""#),
            "the notice links to the boekjaren: {html}"
        );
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
