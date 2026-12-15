// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::testing::prelude::*;

#[laravel::test]
async fn pages_are_dutch_by_default(app: Application) {
    let page = app.get("/").await;
    page.assert_see(r#"<html lang="nl">"#);
    page.assert_inertia().equals("locale", "nl");
}

#[laravel::test]
async fn a_chosen_language_applies_to_the_next_pages(app: Application) {
    let chosen = app.put("/language").from("/").form([("locale", "en")]).await;
    chosen
        .assert_redirect_back_without_errors()
        .assert_session_has("locale", "en");

    let page = app.get("/missing").with_cookies_from(&chosen).await;
    page.assert_not_found().assert_see(r#"<html lang="en">"#);
    page.assert_inertia().component("Error").equals("locale", "en");
}

// The message is a key of the page's `validation` messages (resources/js/lang),
// which the page shows in the user's language.
#[laravel::test]
async fn an_unknown_language_is_refused_with_a_translation_key(app: Application) {
    for locale in ["de", ""] {
        let refused = app.put("/language").from("/").form([("locale", locale)]).await;
        refused
            .assert_redirect_back_with_errors(&["locale"])
            .assert_session_missing("locale");

        app.get("/")
            .with_cookies_from(&refused)
            .await
            .assert_inertia()
            .equals("errors.locale", "language")
            .equals("locale", "nl");
    }
}
