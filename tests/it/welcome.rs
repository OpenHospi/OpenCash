// SPDX-FileCopyrightText: Laravel Holdings Inc.
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::testing::prelude::*;

#[laravel::test]
async fn a_guest_gets_the_landing_page_with_its_title_and_description(app: Application) {
    let page = app.get("/").await;
    page.assert_ok().assert_inertia().component("Welcome");
    page.assert_head()
        .title("OpenCash: gratis boekhouding voor verenigingen")
        .meta(
            "description",
            "Gratis en open source boekhouding voor verenigingen, vooral studie- en studentenverenigingen. Voor studenten, door studenten.",
        )
        .has("canonical");
}

#[laravel::test]
async fn a_signed_in_user_goes_from_the_landing_page_to_the_home_page(app: Application) -> laravel::Result<()> {
    let (_, link) = crate::sign_in::invited(&app, "Synthetica", "synthetica").await?;
    let (session, _) = crate::sign_in::enrolled(&app, &link).await;

    app.get("/")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/home");

    Ok(())
}
