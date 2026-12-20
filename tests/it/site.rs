// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const PAGES: [(&str, &str, &str); 14] = [
    ("/functies", "Site/Features", "Functies"),
    ("/prijzen", "Site/Pricing", "Prijzen"),
    ("/veiligheid", "Site/Security", "Veiligheid en privacy"),
    ("/over", "Site/About", "Over OpenCash"),
    ("/contact", "Site/Contact", "Contact"),
    ("/juridisch/privacyverklaring", "Site/Legal", "Privacyverklaring"),
    (
        "/juridisch/verwerkersovereenkomst",
        "Site/Legal",
        "Verwerkersovereenkomst",
    ),
    ("/juridisch/gebruiksvoorwaarden", "Site/Legal", "Gebruiksvoorwaarden"),
    ("/juridisch/export", "Site/Legal", "Export en overstappen"),
    ("/juridisch/model-dpia", "Site/Legal", "Model-DPIA"),
    (
        "/juridisch/model-privacyverklaring",
        "Site/Legal",
        "Modelparagraaf privacyverklaring",
    ),
    (
        "/juridisch/model-register",
        "Site/Legal",
        "Model-register van verwerkingen",
    ),
    ("/juridisch/toegankelijkheid", "Site/Legal", "Toegankelijkheid"),
    ("/juridisch/kwetsbaarheid-melden", "Site/Legal", "Kwetsbaarheid melden"),
];

fn app_with_a_publisher() -> Application {
    app::testing::configure()
        .with_envs([
            ("OPENCASH_LEGAL_NAME", "Stichting Voorbeeld"),
            ("OPENCASH_KVK", "12345678"),
            ("OPENCASH_ADDRESS", " "),
            ("OPENCASH_EMAIL", "info@example.test"),
        ])
        .create()
}

#[laravel::test]
async fn a_guest_gets_the_home_page_with_its_title_and_description(app: Application) {
    let page = app.get("/").await;
    // A guest's page carries no frame of the app.
    page.assert_ok()
        .assert_inertia()
        .component("Site/Home")
        .missing("shell");
    page.assert_head()
        .title("OpenCash: gratis boekhouding voor verenigingen")
        .meta(
            "description",
            "Gratis en open source boekhouding voor verenigingen, vooral studie- en studentenverenigingen. Voor studenten, door studenten.",
        )
        .link("canonical", "http://localhost")
        .link("alternate", "http://localhost?lang=en")
        .meta("robots", "all")
        .meta("og:locale", "nl_NL")
        .meta("og:image", "http://localhost/og/opencash-nl.png")
        .meta("twitter:card", "summary_large_image")
        .schema("SoftwareApplication");
    // Without a configured publisher there is no stichting to describe.
    assert!(!page.text().contains("Organization"));
}

#[laravel::test]
async fn every_public_page_has_its_own_title_description_and_canonical_link(app: Application) {
    for (path, component, title) in PAGES {
        let page = app.get(path).await;
        page.assert_ok()
            .assert_inertia()
            .component(component)
            .has("publisher")
            .missing("shell");
        page.assert_head()
            .title(&format!("{title} - {}", laravel::config().app.name))
            .has("description")
            .link("canonical", &format!("http://localhost{path}"))
            .link("alternate", &format!("http://localhost{path}?lang=en"))
            .meta("robots", "all")
            .has("og:image");
    }
}

#[laravel::test]
async fn a_public_page_takes_the_chosen_language(app: Application) {
    let chosen = app.put("/language").from("/functies").form([("locale", "en")]).await;
    let page = app.get("/functies").with_cookies_from(&chosen).await;
    page.assert_head()
        .title(&format!("Features - {}", laravel::config().app.name));
}

#[laravel::test]
async fn the_english_address_of_a_page_shows_it_in_english_and_names_both_versions(app: Application) {
    let page = app.get("/prijzen?lang=en").await;
    page.assert_inertia().equals("locale", "en");
    page.assert_head()
        .title(&format!("Pricing - {}", laravel::config().app.name))
        .link("canonical", "http://localhost/prijzen?lang=en")
        .link("alternate", "http://localhost/prijzen")
        .meta("og:locale", "en_GB")
        .meta("og:image", "http://localhost/og/opencash-en.png");
    // Choosing Dutch leaves the English address.
    app.put("/language")
        .with_cookies_from(&page)
        .form([("locale", "nl")])
        .await
        .assert_redirect_to("http://localhost/prijzen");
    // The visitor keeps the language on the next page.
    let page = app.get("/prijzen?lang=en").await;
    app.get("/functies")
        .with_cookies_from(&page)
        .await
        .assert_inertia()
        .equals("locale", "en");
}

/// Returns the text of the `<title>` and of the description in a page's served HTML.
fn title_and_description(html: &str) -> (String, String) {
    let between = |start: &str, end: &str| {
        let rest = &html[html.find(start).expect("the head has the tag") + start.len()..];
        rest[..rest.find(end).expect("the tag ends")].to_owned()
    };
    (
        between("<title data-inertia=\"title\">", "</title>"),
        between("name=\"description\" content=\"", "\""),
    )
}

#[laravel::test]
async fn every_public_page_has_a_title_and_description_of_its_own_in_both_languages(app: Application) {
    for query in ["", "?lang=en"] {
        let mut seen = std::collections::HashSet::new();
        for path in std::iter::once("/").chain(PAGES.map(|(path, _, _)| path)) {
            let html = app.get(format!("{path}{query}")).await.assert_ok().text();
            let (title, description) = title_and_description(&html);
            assert!(seen.insert(title.clone()), "{path}{query} repeats the title {title}");
            assert!(
                seen.insert(description.clone()),
                "{path}{query} repeats the description {description}"
            );
        }
    }
}

#[laravel::test]
async fn the_app_asks_search_engines_to_stay_out(app: Application) {
    app.get("/sign-in")
        .await
        .assert_head()
        .meta("robots", "noindex, nofollow");
}

#[laravel::test(app = app_with_a_publisher)]
async fn the_home_page_describes_the_stichting_with_its_set_details(app: Application) {
    let html = app.get("/").await.text();
    let organization = html
        .split("<script")
        .find(|script| script.contains("\"Organization\"") && script.contains("ld+json"))
        .expect("the home page describes the stichting");
    assert!(organization.contains("\"name\":\"Stichting Voorbeeld\""));
    assert!(organization.contains("\"value\":\"12345678\""));
    assert!(organization.contains("info@example.test"));
    // The address is empty, so it is left out.
    assert!(!organization.contains("\"address\""));
    let application = html
        .split("<script")
        .find(|script| script.contains("SoftwareApplication"))
        .expect("the home page describes OpenCash");
    assert!(application.contains("\"price\":\"0\""));
    assert!(application.contains("\"priceCurrency\":\"EUR\""));
}

#[laravel::test]
async fn a_signed_in_user_goes_from_the_home_page_to_the_app(app: Application) -> laravel::Result<()> {
    let (_, link) = crate::sign_in::invited(&app, "Synthetica").await?;
    let (session, _) = crate::sign_in::enrolled(&app, &link).await;

    app.get("/")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/home");
    // The other public pages stay open to a signed-in user.
    app.get("/functies").with_cookies_from(&session).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn an_unknown_page_or_document_is_not_found(app: Application) {
    app.get("/onbekend").await.assert_not_found();
    // The procedure for demands from justice is an internal text, never a public page.
    app.get("/juridisch/procedure-vorderingen").await.assert_not_found();
}

#[laravel::test(app = app_with_a_publisher)]
async fn the_footer_names_the_set_publisher_details_and_leaves_out_an_empty_one(app: Application) {
    app.get("/contact")
        .await
        .assert_inertia()
        .equals("publisher.name", "Stichting Voorbeeld")
        .equals("publisher.kvk", "12345678")
        .equals("publisher.address", serde_json::Value::Null)
        .equals("publisher.email", "info@example.test");
}

#[laravel::test]
async fn a_legal_page_renders_the_repository_text_with_its_language(app: Application) {
    app.get("/juridisch/privacyverklaring")
        .await
        .assert_inertia()
        .equals("text.lang", "nl")
        .equals("text.folder", "docs/legal/")
        .satisfies("text.markdown", |markdown: String| {
            markdown == include_str!("../../docs/legal/privacyverklaring.md")
        });

    let chosen = app.put("/language").from("/").form([("locale", "en")]).await;
    app.get("/juridisch/privacyverklaring")
        .with_cookies_from(&chosen)
        .await
        .assert_inertia()
        .equals("text.lang", "en")
        .satisfies("text.markdown", |markdown: String| {
            markdown == include_str!("../../docs/legal/privacy-statement.md")
        });
    // The verwerkersovereenkomst exists in Dutch only, and version 1.0 is adopted.
    app.get("/juridisch/verwerkersovereenkomst")
        .with_cookies_from(&chosen)
        .await
        .assert_inertia()
        .equals("text.lang", "nl");
    // The models are for a Dutch bestuur, so an English reader gets them in Dutch too.
    for (path, text) in [
        ("/juridisch/model-dpia", include_str!("../../docs/legal/model-dpia.md")),
        (
            "/juridisch/model-privacyverklaring",
            include_str!("../../docs/legal/model-privacyverklaring.md"),
        ),
        (
            "/juridisch/model-register",
            include_str!("../../docs/legal/model-register.md"),
        ),
    ] {
        app.get(path)
            .with_cookies_from(&chosen)
            .await
            .assert_inertia()
            .equals("text.lang", "nl")
            .satisfies("text.markdown", |markdown: String| markdown == text);
    }

    app.get("/juridisch/kwetsbaarheid-melden")
        .await
        .assert_inertia()
        .equals("text.lang", "en")
        .equals("text.folder", "")
        .satisfies("text.markdown", |markdown: String| {
            markdown == include_str!("../../SECURITY.md")
        });
}

#[laravel::test]
async fn the_sitemap_lists_every_public_page_in_both_languages_and_robots_names_it(app: Application) {
    let sitemap = app.get("/sitemap.xml").await;
    sitemap
        .assert_ok()
        .assert_header("content-type", "application/xml; charset=utf-8");
    let xml = sitemap.text();
    let listed: Vec<&str> = xml
        .split("<loc>")
        .skip(1)
        .filter_map(|rest| rest.split("</loc>").next())
        .collect();
    let mut expected = Vec::new();
    for path in std::iter::once("").chain(PAGES.map(|(path, _, _)| path)) {
        expected.push(format!("http://localhost{path}"));
        expected.push(format!("http://localhost{path}?lang=en"));
    }
    assert_eq!(listed, expected);
    assert_eq!(
        xml.matches("hreflang=\"en\" href=\"http://localhost/prijzen?lang=en\"")
            .count(),
        2
    );
    for url in listed {
        let path = url.trim_start_matches("http://localhost");
        app.get(if path.starts_with('?') {
            format!("/{path}")
        } else {
            path.to_owned()
        })
        .await
        .assert_ok();
    }

    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=utf-8")
        .assert_see("User-agent: *")
        .assert_see("Sitemap: http://localhost/sitemap.xml");
}

// NOTE: RFC 9116 sections 2.5.3, 2.5.5 and 3: Contact and one Expires are required, Expires is
// RECOMMENDED less than a year ahead, the file is text/plain in UTF-8.
#[laravel::test]
async fn security_txt_follows_rfc_9116(app: Application) {
    let response = app.get("/.well-known/security.txt").await;
    response
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=utf-8");
    let body = response.text();
    let field = |name: &str| -> Vec<&str> {
        body.lines()
            .filter_map(|line| line.strip_prefix(&format!("{name}: ")))
            .collect()
    };

    assert_eq!(
        field("Contact"),
        [
            "mailto:security@opencash.nl",
            "https://github.com/OpenHospi/OpenCash/security/advisories/new"
        ]
    );
    assert_eq!(field("Preferred-Languages"), ["nl, en"]);
    assert_eq!(field("Canonical"), ["http://localhost/.well-known/security.txt"]);
    let expires = field("Expires");
    assert_eq!(expires.len(), 1);
    let expires: Timestamp = expires[0].parse().expect("Expires is an RFC 3339 date-time");
    let now = laravel::now().timestamp();
    assert!(expires > now);
    assert!(expires < now + laravel::time::SignedDuration::from_hours(365 * 24));
}

#[laravel::test]
async fn the_pricing_page_shows_the_running_costs_with_btw_and_a_total_that_adds_up(app: Application) {
    // NOTE: 21% btw per line, half up: 1099 -> 1330, 649 -> 785; the domain's 699 a year is 846
    // with btw, 70.5 a month, half up 71. The total is the sum of the lines: 2971.
    app.get("/prijzen")
        .await
        .assert_inertia()
        .component("Site/Pricing")
        .equals("prices.checked", "2026-12-20")
        .equals("prices.hetzner_app", 1099)
        .equals("prices.app", 1330)
        .equals("prices.vault", 785)
        .equals("prices.storage", 785)
        .equals("prices.domain_year_incl", 846)
        .equals("prices.domain_month", 71)
        .equals("prices.total", 1330 + 785 + 785 + 71)
        .equals("prices.congressus_plus", 4400);
}
