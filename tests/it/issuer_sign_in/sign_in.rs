// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The sign-in through the issuer: the code flow, the account by issuer and `sub`, the one-factor
//! scope and every check of the answer.

use super::*;

// NOTE: OIDC Core 1.0 section 3.1.2.1 and RFC 7636 section 4.3: code flow, PKCE S256, state and nonce;
// ASVS 5.0 10.2.3: only the scopes OpenCash needs.
#[laravel::test]
async fn the_link_of_a_vereniging_with_an_issuer_goes_to_its_authorization_endpoint(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;

    let request = authorization(&app.get("/v/a").await);
    assert_eq!(request["response_type"], "code");
    assert_eq!(request["client_id"], CLIENT_ID);
    assert_eq!(request["scope"], "openid email profile");
    assert_eq!(request["code_challenge_method"], "S256");
    assert_eq!(request["code_challenge"].len(), 43);
    assert_eq!(
        request["redirect_uri"],
        format!("{}/sign-in/issuer/callback", app_url())
    );
    assert!(request["state"].len() >= 32 && request["nonce"].len() >= 32);

    // The `bank` scope only while the vereniging prefills the IBAN (Congressus kennisbank 2637210).
    a.scope(async || {
        let mut issuer = Issuer::of(a).await?.expect("an issuer");
        update!(issuer { prefill_iban: true }).await.map(drop)
    })
    .await?;
    assert_eq!(
        authorization(&app.get("/v/a").await)["scope"],
        "openid email profile bank"
    );

    Ok(())
}

#[laravel::test]
async fn a_member_signs_in_with_one_factor_into_a_new_account_without_a_role(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let before = users(a).await?;

    let back = sign_in(&app, &idp, "1234", "lid@example.test").await;
    back.assert_redirect_to("/home");

    // NOTE: RFC 6749 section 2.3.1: client_secret_basic, and RFC 7636 section 4.5: the verifier.
    http.assert_sent(|request| {
        request.url() == format!("{ISSUER}/oauth/token")
            && request.has_header(
                "authorization",
                &format!(
                    "Basic {}",
                    base64::engine::general_purpose::STANDARD.encode(format!("{CLIENT_ID}:{SECRET}"))
                ),
            )
            && request.data()["code_verifier"]
                .as_str()
                .is_some_and(|verifier| verifier.len() == 43)
            && request.data()["grant_type"] == "authorization_code"
    });
    assert_eq!(users(a).await?, before + 1);
    let (user, role, audited) = a
        .scope(async || {
            let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
            let role = user.role().await?;
            let audited = AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::SignedInWithOneFactor))
                .filter(AuditRecord::subject_id.eq(i64::from(user.id)))
                .exists()
                .await?;
            Ok((user, role, audited))
        })
        .await?;
    assert!(role.is_none());
    assert!(audited);
    assert_eq!(a.scope(async || user.person().await).await?.email, "lid@example.test");
    assert!(user.issuer_subject.is_some());

    app.get("/home").with_cookies_from(&back).await.assert_ok();

    // The same subject signs in again as the same account.
    sign_in(&app, &idp, "1234", "lid@example.test")
        .await
        .assert_redirect_to("/home");
    assert_eq!(users(a).await?, before + 1);

    Ok(())
}

// NOTE: ASVS 5.0 6.3.5 and the decision on #445: an issuer sign-in records its browser as the passkey
// sign-in does; the sign-in that makes the account sends no notice, a later one from another browser does.
#[laravel::test]
async fn an_issuer_sign_in_from_an_unknown_browser_tells_the_user(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let queue = queue::fake();

    let first = sign_in(&app, &idp, "77", "zeven@example.test").await;
    first.assert_redirect_to("/home");
    let known = first.cookie(DEVICE_COOKIE).expect("the device cookie");
    queue.assert_not_pushed::<UnknownDeviceNotice>();

    // The browser of the first sign-in is known.
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("77", &request["nonce"])),
        info("77", "zeven@example.test"),
    );
    app.get(format!("/sign-in/issuer/callback?code=c1&state={}", request["state"]))
        .with_cookies_from(&start)
        .cookie(DEVICE_COOKIE, &known)
        .await
        .assert_redirect_to("/home");
    queue.assert_not_pushed::<UnknownDeviceNotice>();

    // Another browser is not.
    sign_in(&app, &idp, "77", "zeven@example.test")
        .await
        .assert_redirect_to("/home");
    queue.assert_pushed::<UnknownDeviceNotice>();

    Ok(())
}

// NOTE: ASVS 5.0 6.3.3 relaxation and 6.8.4 (ARCHITECTURE 4.4): a one-factor sign-in reaches only what
// a member without a role reaches, whatever role the account holds.
#[laravel::test]
async fn a_one_factor_sign_in_reaches_no_role_until_the_amr_proves_more(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    sign_in(&app, &idp, "77", "bestuur@example.test")
        .await
        .assert_redirect_to("/home");
    let user = a
        .scope(async || {
            let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
            give_role(&pen, user.id, Grant::Bestuur).await?;
            Ok(user)
        })
        .await?;
    assert!(a.scope(async || user.role().await).await?.is_some());

    let one = sign_in(&app, &idp, "77", "bestuur@example.test").await;
    let home = app.get("/home").with_cookies_from(&one).await;
    assert_eq!(home.assert_ok().assert_inertia().prop("ledger"), Some(&Value::Null));
    // Without a passkey, a role page sends the one-factor session to add one (owner, 2026-12-18).
    app.get("/boekingen")
        .with_cookies_from(&one)
        .await
        .assert_redirect_to("/account/passkeys");
    app.get(SETTINGS)
        .with_cookies_from(&one)
        .await
        .assert_redirect_to("/account/passkeys");

    // RFC 8176: `mfa` proves more than one factor.
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    let mut strong = claims("77", &request["nonce"]);
    strong["amr"] = json!(["pwd", "mfa"]);
    idp.answer(idp.sign(&strong), info("77", "bestuur@example.test"));
    let more = callback(&app, &start, &format!("code=c2&state={}", request["state"])).await;
    more.assert_redirect_to("/home");
    app.get("/boekingen").with_cookies_from(&more).await.assert_ok();
    let audited = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::SignedInWithMoreFactors))
                .exists()
                .await
        })
        .await?;
    assert!(audited);

    Ok(())
}

// NOTE: decision on #444 (2026-12-17): where every role needs a passkey that cannot be backed up, an
// issuer sign-in proves none, so even one of more factors reaches no role.
#[laravel::test]
async fn an_issuer_sign_in_reaches_no_role_where_a_hardware_key_is_required(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    sign_in(&app, &idp, "88", "kas@example.test")
        .await
        .assert_redirect_to("/home");
    a.scope(async || {
        let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
        give_role(&pen, user.id, Grant::Bestuur).await?;
        Vereniging::require_hardware_key(&pen, true).await
    })
    .await?;

    let start = app.get("/v/a").await;
    let request = authorization(&start);
    let mut strong = claims("88", &request["nonce"]);
    strong["amr"] = json!(["pwd", "mfa"]);
    idp.answer(idp.sign(&strong), info("88", "kas@example.test"));
    let more = callback(&app, &start, &format!("code=c2&state={}", request["state"])).await;
    more.assert_redirect_to("/home");
    app.get("/boekingen")
        .with_cookies_from(&more)
        .await
        .assert_redirect_to("/account/passkeys");
    app.get("/home").with_cookies_from(&more).await.assert_ok();

    Ok(())
}

/// Starts a sign-in, lets `change` spoil the answer, and asserts that it is refused with nothing made.
async fn refused(
    app: &Application,
    idp: &Idp,
    a: VerenigingId,
    change: impl FnOnce(&HashMap<String, String>) -> (String, Value, String),
) -> laravel::Result<()> {
    let before = users(a).await?;
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    let (id_token, info, query) = change(&request);
    idp.answer(id_token, info);
    let back = callback(app, &start, &query).await;
    back.assert_redirect_to("/sign-in");
    assert_reason(app, &back, "refused").await;
    app.get("/home").with_cookies_from(&back).await.assert_redirect();
    assert_eq!(users(a).await?, before);

    Ok(())
}

// NOTE: OIDC Core 1.0 section 3.1.3.7, RFC 6749 section 10.12 and RFC 9207: each check refuses alone.
#[laravel::test]
async fn refuses_every_answer_that_fails_a_check(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let ok = |request: &HashMap<String, String>| format!("code=c&state={}", request["state"]);
    let idp = &idp;
    let spoiled = |change: fn(&mut Value)| {
        move |request: &HashMap<String, String>| {
            let mut claims = claims("9", &request["nonce"]);
            change(&mut claims);
            (idp.sign(&claims), info("9", "negen@example.test"), ok(request))
        }
    };

    // The state of another sign-in.
    refused(&app, idp, a, |request| {
        (
            idp.sign(&claims("9", &request["nonce"])),
            info("9", "n@example.test"),
            "code=c&state=forged".to_owned(),
        )
    })
    .await?;
    // The issuer reports a refusal.
    refused(&app, idp, a, |request| {
        (
            String::new(),
            Value::Null,
            format!("error=access_denied&state={}", request["state"]),
        )
    })
    .await?;
    // An `iss` parameter of another issuer (RFC 9207 section 2.4).
    refused(&app, idp, a, |request| {
        (
            idp.sign(&claims("9", &request["nonce"])),
            info("9", "n@example.test"),
            format!("{}&iss=https%3A%2F%2Fevil.example.test", ok(request)),
        )
    })
    .await?;
    refused(&app, idp, a, spoiled(|c| c["nonce"] = json!("another"))).await?;
    refused(&app, idp, a, spoiled(|c| c["iss"] = json!("https://evil.example.test"))).await?;
    refused(&app, idp, a, spoiled(|c| c["aud"] = json!("another-client"))).await?;
    refused(&app, idp, a, spoiled(|c| c["exp"] = json!(now() - 3600))).await?;
    // Signed by another key.
    let stranger = Idp::new();
    refused(&app, idp, a, |request| {
        (
            stranger.sign(&claims("9", &request["nonce"])),
            info("9", "n@example.test"),
            ok(request),
        )
    })
    .await?;
    // A header that names HS256, or `none` with no signature (RFC 8725 section 3.1).
    refused(&app, idp, a, |request| {
        (
            idp.sign_as("HS256", &claims("9", &request["nonce"])),
            info("9", "n@example.test"),
            ok(request),
        )
    })
    .await?;
    refused(&app, idp, a, |request| {
        let header = b64(br#"{"alg":"none"}"#);
        let payload = b64(claims("9", &request["nonce"]).to_string().as_bytes());
        (format!("{header}.{payload}."), info("9", "n@example.test"), ok(request))
    })
    .await?;
    // A userinfo of another subject (OIDC Core 1.0 section 5.3.4).
    refused(&app, idp, a, |request| {
        (
            idp.sign(&claims("9", &request["nonce"])),
            info("10", "n@example.test"),
            ok(request),
        )
    })
    .await?;

    Ok(())
}

#[laravel::test]
async fn each_answer_works_once(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("5", &request["nonce"])),
        info("5", "vijf@example.test"),
    );
    let query = format!("code=c&state={}", request["state"]);

    callback(&app, &start, &query).await.assert_redirect_to("/home");
    let again = callback(&app, &start, &query).await;
    again.assert_redirect_to("/sign-in");
    assert_reason(&app, &again, "refused").await;

    Ok(())
}

// NOTE: ASVS 5.0 6.8.1 and auth-security: an e-mail address never links an account.
#[laravel::test]
async fn an_address_that_signs_in_with_a_passkey_is_never_linked_by_e_mail(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let before = users(a).await?;

    let back = sign_in(&app, &idp, "1", "pen@example.test").await;
    back.assert_redirect_to("/sign-in");
    assert_reason(&app, &back, "email_taken").await;
    assert_eq!(users(a).await?, before);
    let pen_row = a.scope(async || User::find_or_fail(pen.id).await).await?;
    assert!(pen_row.issuer_subject.is_none());

    // Without an address the issuer gives, no account is made either.
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("2", &request["nonce"])), json!({ "sub": "2" }));
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "no_email").await;
    assert_eq!(users(a).await?, before);

    Ok(())
}

// NOTE: owner, 2026-12-18 (#707): the e-mail page looks the address up and sends an account that signs
// in through the issuer there, whatever its domain.
#[laravel::test]
async fn the_e_mail_page_sends_an_issuer_account_to_its_issuer(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    sign_in(&app, &idp, "61", "lid@gmail.com")
        .await
        .assert_redirect_to("/home");

    let posted = app.post("/sign-in").form([("email", "Lid@Gmail.com")]).await;
    let request = authorization(&posted);
    assert_eq!(request["client_id"], CLIENT_ID);

    Ok(())
}
