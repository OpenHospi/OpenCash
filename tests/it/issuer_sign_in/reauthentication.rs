// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Signing in again at the issuer before adding a first passkey.

use super::*;

/// Spoils the claims of an ID token.
type Spoiler = fn(&mut Value);

/// Asks a re-authentication from the passkeys page and comes back with an ID token `change` may
/// spoil; returns the callback's response.
async fn reauthenticated(
    app: &Application,
    idp: &Idp,
    session: &TestResponse,
    sub: &str,
    change: impl FnOnce(&mut Value),
) -> TestResponse {
    let start = app.post("/account/passkeys/issuer").with_cookies_from(session).await;
    let request = authorization(&start);
    // NOTE: OIDC Core 1.0 section 3.1.2.1: `prompt=login` and `max_age=0` ask an active re-authentication.
    assert_eq!(request["prompt"], "login");
    assert_eq!(request["max_age"], "0");
    let mut claims = claims(sub, &request["nonce"]);
    change(&mut claims);
    idp.answer(idp.sign(&claims), info(sub, "lid@example.test"));
    let back = callback(app, &start, &format!("code=c9&state={}", request["state"])).await;
    back.assert_redirect_to("/account/passkeys");
    back
}

async fn passkeys_page(app: &Application, session: &TestResponse) -> Value {
    let props = app
        .get("/account/passkeys")
        .with_cookies_from(session)
        .await
        .assert_inertia()
        .component("Account/Passkeys")
        .page()
        .props
        .clone();

    Value::Object(props)
}

async fn add_first(app: &Application, session: &TestResponse) -> TestResponse {
    let page = app.get("/account/passkeys").with_cookies_from(session).await;
    let add = page
        .assert_inertia()
        .prop("add")
        .cloned()
        .expect("the creation challenge");
    let body = json!({ "credential": Authenticator::new().create(&add, UP | UV), "name": "Telefoon" });
    app.post("/account/passkeys").with_cookies_from(&page).json(body).await
}

async fn passkeys(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging.scope(async || Passkey::query().count().await).await
}

// NOTE: ASVS 5.0 7.5.1 and #475: a user who signs in through the issuer and holds no passkey adds the
// first after signing in again there.
#[laravel::test]
async fn an_issuer_user_adds_a_first_passkey_after_signing_in_again_there(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let session = join(&app, &idp, a, "1234", "lid@example.test").await;
    let before = passkeys(a).await?;

    let props = passkeys_page(&app, &session).await;
    assert!(props["confirm"].is_null());
    assert_eq!(props["issuer"], json!({ "reauthenticated": false }));
    add_first(&app, &session).await.assert_status(422);
    assert_eq!(passkeys(a).await?, before);

    let back = reauthenticated(&app, &idp, &session, "1234", |_| {}).await;
    assert_eq!(
        passkeys_page(&app, &back).await["issuer"],
        json!({ "reauthenticated": true })
    );
    let added = add_first(&app, &back).await;
    added.assert_redirect_to("/account/passkeys");
    assert_eq!(passkeys(a).await?, before + 1);

    // The proof works once, and a user with a passkey signs in afresh with it.
    let props = passkeys_page(&app, &added).await;
    assert!(props["issuer"].is_null());
    assert!(!props["confirm"].is_null());

    Ok(())
}

// NOTE: OIDC Core 1.0 section 3.1.2.1 (`max_age`) and section 3.1.3.7: the token of a re-authentication
// proves a sign-in since the request, of the same issuer identity.
#[laravel::test]
async fn a_re_authentication_without_a_fresh_auth_time_or_of_another_member_is_refused(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let session = join(&app, &idp, a, "1234", "lid@example.test").await;
    join(&app, &idp, a, "5678", "ander@example.test")
        .await
        .assert_redirect_to("/home");

    let spoilers: [(&str, Spoiler); 3] = [
        ("1234", |claims| {
            claims.as_object_mut().expect("claims").remove("auth_time");
        }),
        ("1234", |claims| claims["auth_time"] = json!(now() - 3600)),
        ("5678", |_| {}),
    ];
    for (sub, change) in spoilers {
        let back = reauthenticated(&app, &idp, &session, sub, change).await;
        let page = app.get("/account/passkeys").with_cookies_from(&back).await;
        let inertia = page.assert_inertia();
        assert_eq!(inertia.page().flash["issuer"], "refused");
        assert_eq!(inertia.prop("issuer"), Some(&json!({ "reauthenticated": false })));
        add_first(&app, &back).await.assert_status(422);
    }
    assert_eq!(passkeys(a).await?, 0);

    Ok(())
}

#[laravel::test]
async fn only_a_user_who_signs_in_through_the_issuer_is_sent_there_again(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, other) = vereniging(&app, "B").await?;
    connect(&app, a, &pen).await;

    // A passkey user of the vereniging with the issuer, and one of another vereniging.
    for (vereniging, user) in [(a, &pen), (b, &other)] {
        as_user(app.post("/account/passkeys/issuer"), vereniging, user)
            .await
            .assert_not_found();
    }
    assert_eq!(
        as_user(app.get("/account/passkeys"), a, &pen)
            .await
            .assert_inertia()
            .prop("issuer"),
        Some(&Value::Null)
    );
    app.post("/account/passkeys/issuer")
        .await
        .assert_redirect_to("/sign-in");
    http.assert_not_sent(|request| request.url().starts_with(&format!("{ISSUER}/oauth/token")));

    Ok(())
}

#[laravel::test]
async fn a_signed_in_browser_never_completes_a_sign_in_through_the_callback(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let session = join(&app, &idp, a, "1234", "lid@example.test").await;

    let back = callback(&app, &session, "code=c&state=s").await;
    back.assert_redirect_to("/home");

    Ok(())
}
