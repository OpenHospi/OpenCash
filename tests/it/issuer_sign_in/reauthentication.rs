// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Signing in again at the issuer before adding a first passkey, handing the own account over,
//! giving a new e-mail address or ending the other sessions.

use super::*;

/// Spoils the claims of an ID token.
type Spoiler = fn(&mut Value);

/// Asks a re-authentication from the passkeys page for the purpose in `body` and comes back with an
/// ID token `change` may spoil; returns the callback's response.
async fn reauthenticated(
    app: &Application,
    idp: &Idp,
    session: &TestResponse,
    sub: &str,
    body: Value,
    change: impl FnOnce(&mut Value),
) -> TestResponse {
    let start = app
        .post("/account/passkeys/issuer")
        .with_cookies_from(session)
        .json(body)
        .await;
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
    assert_eq!(props["issuer"], json!({ "reauthenticated": false, "handover": false }));
    add_first(&app, &session).await.assert_status(422);
    assert_eq!(passkeys(a).await?, before);

    let back = reauthenticated(&app, &idp, &session, "1234", json!({}), |_| {}).await;
    assert_eq!(
        passkeys_page(&app, &back).await["issuer"],
        json!({ "reauthenticated": true, "handover": false })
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
        let back = reauthenticated(&app, &idp, &session, sub, json!({}), change).await;
        let page = app.get("/account/passkeys").with_cookies_from(&back).await;
        let inertia = page.assert_inertia();
        assert_eq!(inertia.page().flash["issuer"], "refused");
        assert_eq!(
            inertia.prop("issuer"),
            Some(&json!({ "reauthenticated": false, "handover": false }))
        );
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

/// A bestuurslid who signs in through the issuer with more than one factor and holds no passkey;
/// returns the vereniging, the user and the signed-in session.
async fn issuer_bestuurslid(app: &Application, idp: &Idp) -> laravel::Result<(VerenigingId, User, TestResponse)> {
    let (a, pen) = vereniging(app, "A").await?;
    connect(app, a, &pen).await;
    join(app, idp, a, "77", "penningmeester@example.test")
        .await
        .assert_redirect_to("/home");
    let user = a
        .scope(async || {
            let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
            give_role(&pen, user.id, Grant::Bestuur).await?;
            Ok(user)
        })
        .await?;
    let start = start(app, "penningmeester@example.test").await;
    let request = authorization(&start);
    let mut strong = claims("77", &request["nonce"]);
    strong["amr"] = json!(["pwd", "mfa"]);
    idp.answer(idp.sign(&strong), info("77", "penningmeester@example.test"));
    let session = callback(app, &start, &format!("code=c2&state={}", request["state"])).await;
    session.assert_redirect_to("/home");

    Ok((a, user, session))
}

async fn hand_over(app: &Application, session: &TestResponse) -> TestResponse {
    app.post("/account/handover")
        .with_cookies_from(session)
        .json(json!({ "name": "Nieuwe Penningmeester" }))
        .await
}

async fn handed_over(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::AccountHandedOver))
                .count()
                .await
        })
        .await
}

// NOTE: ASVS 5.0 7.5.1 and the decision on #902: a holder who signs in through the issuer and holds no
// passkey hands the own account over after signing in again there.
#[laravel::test]
async fn an_issuer_holder_hands_the_own_account_over_after_signing_in_again_there(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let (a, user, session) = issuer_bestuurslid(&app, &idp).await?;

    let props = passkeys_page(&app, &session).await;
    assert_eq!(props["handover"], json!(true));
    assert_eq!(props["issuer"], json!({ "reauthenticated": false, "handover": false }));
    hand_over(&app, &session).await.assert_invalid(&["credential"]);

    let back = reauthenticated(&app, &idp, &session, "77", json!({ "handover": true }), |_| {}).await;
    assert_eq!(
        passkeys_page(&app, &back).await["issuer"],
        json!({ "reauthenticated": true, "handover": true })
    );
    hand_over(&app, &back).await.assert_redirect_to("/sign-in");

    let renamed = a
        .scope(async || {
            let row = User::find_or_fail(user.id).await?;
            Ok((
                row.person().await?.name,
                row.issuer_subject_index,
                row.sessions_ended_at,
            ))
        })
        .await?;
    assert_eq!(renamed.0, "Nieuwe Penningmeester");
    assert_eq!(renamed.1, None);
    assert!(renamed.2.is_some());
    assert_eq!(handed_over(a).await?, 1);

    Ok(())
}

// NOTE: OIDC Core 1.0 section 3.1.2.1 and section 3.1.3.7 item 13, decision on #902: a token without
// `auth_time` proves nothing, and the issuer's sign-in counts for 5 minutes.
#[laravel::test]
async fn a_handover_without_auth_time_or_after_five_minutes_is_refused(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let (a, _, session) = issuer_bestuurslid(&app, &idp).await?;

    let without = reauthenticated(&app, &idp, &session, "77", json!({ "handover": true }), |claims| {
        claims.as_object_mut().expect("claims").remove("auth_time");
    })
    .await;
    let page = app.get("/account/passkeys").with_cookies_from(&without).await;
    assert_eq!(page.assert_inertia().page().flash["issuer"], "refused");
    hand_over(&app, &without).await.assert_invalid(&["credential"]);

    let back = reauthenticated(&app, &idp, &session, "77", json!({ "handover": true }), |_| {}).await;
    app.travel(5.minutes());
    hand_over(&app, &back).await.assert_invalid(&["credential"]);
    assert_eq!(handed_over(a).await?, 0);

    Ok(())
}

// NOTE: ASVS 5.0 7.5.1 and decision on #1091 (2026-12-20): a user without a passkey gives a new
// e-mail address after signing in again at the issuer, and comes back to Profiel.
#[laravel::test]
async fn an_issuer_user_gives_a_new_address_after_signing_in_again_there(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let session = join(&app, &idp, a, "1234", "lid@example.test").await;

    let page = app.get("/account/profiel").with_cookies_from(&session).await;
    page.assert_inertia()
        .component("Account/Profiel")
        .equals("confirm", Value::Null)
        .equals("issuer", true)
        .equals("reauthenticated", false);
    app.post("/account/e-mail")
        .with_cookies_from(&page)
        .json(json!({ "email": "nieuw@example.test" }))
        .await
        .assert_invalid(&["credential"]);

    let start = app
        .post("/account/passkeys/issuer")
        .with_cookies_from(&session)
        .json(json!({ "back": "profiel" }))
        .await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("1234", &request["nonce"])),
        info("1234", "lid@example.test"),
    );
    let back = callback(&app, &start, &format!("code=c9&state={}", request["state"])).await;
    back.assert_redirect_to("/account/profiel");
    let page = app.get("/account/profiel").with_cookies_from(&back).await;
    page.assert_inertia().equals("reauthenticated", true);

    let asked = app
        .post("/account/e-mail")
        .with_cookies_from(&page)
        .json(json!({ "email": "nieuw@example.test" }))
        .await;
    asked.assert_redirect_to("/account/profiel");
    assert_eq!(queue.pushed::<app::mail::EmailConfirmation>().len(), 1);

    // A later re-authentication for another purpose returns to Passkeys.
    reauthenticated(&app, &idp, &asked, "1234", json!({}), |_| {}).await;

    Ok(())
}

// NOTE: ASVS 5.0 7.5.2: a user without a passkey ends the other sessions only after signing in
// again at the issuer, and comes back to Sessies.
#[laravel::test(app = crate::my_account::sessions_in_the_database)]
async fn an_issuer_user_ends_the_other_sessions_after_signing_in_again_there(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let phone = join(&app, &idp, a, "1234", "lid@example.test").await;
    let here = sign_in(&app, &idp, "1234", "lid@example.test").await;

    let page = app.get("/account/sessies").with_cookies_from(&here).await;
    page.assert_inertia()
        .component("Account/Sessies")
        .has_count("sessions", 2)
        .equals("confirm", Value::Null)
        .equals("issuer", true)
        .equals("reauthenticated", false);
    app.delete("/sessions/others")
        .with_cookies_from(&page)
        .json(json!({}))
        .await
        .assert_invalid(&["credential"]);
    app.get("/home").with_cookies_from(&phone).await.assert_ok();

    let start = app
        .post("/account/passkeys/issuer")
        .with_cookies_from(&here)
        .json(json!({ "back": "sessies" }))
        .await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("1234", &request["nonce"])),
        info("1234", "lid@example.test"),
    );
    let back = callback(&app, &start, &format!("code=c9&state={}", request["state"])).await;
    back.assert_redirect_to("/account/sessies");
    let page = app.get("/account/sessies").with_cookies_from(&back).await;
    page.assert_inertia().equals("reauthenticated", true);

    let ended = app
        .delete("/sessions/others")
        .with_cookies_from(&page)
        .from("/account/sessies")
        .json(json!({}))
        .await;
    ended.assert_redirect_to("/account/sessies");
    app.get("/home")
        .with_cookies_from(&phone)
        .await
        .assert_redirect_to("/sign-in");
    app.get("/home").with_cookies_from(&ended).await.assert_ok();

    // The sign-in again counts once.
    app.delete("/sessions/others")
        .with_cookies_from(&ended)
        .json(json!({}))
        .await
        .assert_invalid(&["credential"]);

    Ok(())
}
