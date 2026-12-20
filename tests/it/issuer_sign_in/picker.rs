// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! "Inloggen via je vereniging": the list of verenigingen with an issuer, the pick and the cookie
//! that remembers it.

use app::http::handlers::sign_in_verenigingen::VERENIGING_COOKIE;
use app::models::VerenigingStatus;
use laravel::db;

use super::*;

/// Records the KvK plaats a signup of the current vereniging gave.
async fn signed_up_in(city: &str) -> laravel::Result<()> {
    db::query!(
        "INSERT INTO signups (kvk_check, city, sign_in, email_domain, board_role, about, link, name_key, role_address_index)
         VALUES ('none', {city}, 'congressus', 'example.test', 'penningmeester', 'Synthetisch', 'https://example.test',
                 {city}, '\\x00')"
    )
    .statement()
    .await
    .map(drop)
}

async fn set_status(vereniging: VerenigingId, status: VerenigingStatus) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            let mut row = Vereniging::find_or_fail(vereniging).await?;
            update!(row { status: status }).await.map(drop)
        })
        .await
}

// NOTE: owner, 2026-12-19 (#812): the list holds the approved verenigingen with an issuer, by name and
// KvK plaats; a pending, suspended or issuer-less one is not in it.
#[laravel::test]
async fn the_list_names_the_approved_verenigingen_with_an_issuer_by_name_and_plaats(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen_a) = vereniging(&app, "Studievereniging Proef").await?;
    connect(&app, a, &pen_a).await;
    a.scope(async || signed_up_in("Groningen").await).await?;
    let (b, pen_b) = vereniging(&app, "Alfa").await?;
    connect(&app, b, &pen_b).await;
    vereniging(&app, "Zonder uitgever").await?;
    let (pending, pen_p) = vereniging(&app, "Wachtend").await?;
    connect(&app, pending, &pen_p).await;
    set_status(pending, VerenigingStatus::Pending).await?;
    let (suspended, pen_s) = vereniging(&app, "Geschorst").await?;
    connect(&app, suspended, &pen_s).await;
    set_status(suspended, VerenigingStatus::Suspended).await?;

    let list = app.get("/sign-in/verenigingen").await;
    list.assert_ok();
    assert_eq!(
        list.json(),
        json!([
            { "id": i64::from(b), "name": "Alfa", "city": null, "logo": null },
            { "id": i64::from(a), "name": "Studievereniging Proef", "city": "Groningen", "logo": null },
        ])
    );

    Ok(())
}

// NOTE: owner, 2026-12-19 (#812): a pick goes to that vereniging's issuer and a first-party cookie
// remembers it, holding the id alone, HttpOnly and SameSite=Lax.
#[laravel::test]
async fn a_pick_goes_to_the_issuer_and_the_sign_in_page_offers_it_next_time(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "Proef").await?;
    connect(&app, a, &pen).await;

    let picked = pick(&app, a).await;
    assert_eq!(authorization(&picked)["client_id"], CLIENT_ID);
    picked.assert_cookie(VERENIGING_COOKIE, &i64::from(a).to_string());
    let set_cookie = picked
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find(|value| value.starts_with(&format!("{VERENIGING_COOKIE}=")))
        .expect("the cookie");
    assert!(set_cookie.contains("HttpOnly"), "{set_cookie}");
    assert!(set_cookie.contains("SameSite=Lax"), "{set_cookie}");

    for page in ["/sign-in", "/sign-in/methods"] {
        app.get(page)
            .cookie(VERENIGING_COOKIE, i64::from(a).to_string())
            .await
            .assert_inertia()
            .equals(
                "last",
                json!({ "id": i64::from(a), "name": "Proef", "city": null, "logo": null }),
            );
        app.get(page).await.assert_inertia().equals("last", Value::Null);
    }
    // A remembered vereniging that lost its issuer is offered no more.
    let (b, _) = vereniging(&app, "Zonder").await?;
    app.get("/sign-in")
        .cookie(VERENIGING_COOKIE, i64::from(b).to_string())
        .await
        .assert_inertia()
        .equals("last", Value::Null);

    Ok(())
}

// NOTE: ASVS 5.0 6.8.1: only a listed vereniging's issuer is reached, so a forged id goes nowhere.
#[laravel::test]
async fn a_pick_of_an_unlisted_vereniging_is_refused(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    set_status(a, VerenigingStatus::Pending).await?;
    let (b, _) = vereniging(&app, "B").await?;

    for vereniging in [a, b, VerenigingId::from(i64::from(b) + 1000)] {
        app.post("/sign-in/verenigingen")
            .from("/sign-in/methods")
            .json(json!({ "vereniging": i64::from(vereniging) }))
            .await
            .assert_invalid_messages(&[("vereniging", "unknownVereniging")])
            .assert_cookie_missing(VERENIGING_COOKIE);
    }

    Ok(())
}

// NOTE: owner, 2026-12-19 (#812): a sign-in through the issuer, an invitation accepted at the issuer
// included, remembers its vereniging for this browser.
#[laravel::test]
async fn a_sign_in_at_the_issuer_remembers_its_vereniging(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;

    join(&app, &idp, a, "71", "lid@example.test")
        .await
        .assert_redirect_to("/home")
        .assert_cookie(VERENIGING_COOKIE, &i64::from(a).to_string());

    Ok(())
}
