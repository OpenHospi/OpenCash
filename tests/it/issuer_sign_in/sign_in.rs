// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The sign-in through the issuer: the code flow, the account by issuer and `sub`, the one-factor
//! scope and every check of the answer.

use super::*;

// NOTE: OIDC Core 1.0 section 3.1.2.1 and RFC 7636 section 4.3: code flow, PKCE S256, state and nonce;
// ASVS 5.0 10.2.3: only the scopes OpenCash needs.
#[laravel::test]
async fn an_invitation_goes_to_the_issuers_authorization_endpoint(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let (_, link) = invite(&app, a, "lid@example.test").await?;

    let request = authorization(&accept_through_issuer(&app, &link).await);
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
        authorization(&accept_through_issuer(&app, &link).await)["scope"],
        "openid email profile bank"
    );

    Ok(())
}

#[laravel::test]
async fn an_invited_member_links_the_issuer_account_and_signs_in_with_one_factor(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let before = users(a).await?;

    let back = join(&app, &idp, a, "1234", "lid@example.test").await;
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
    let (user, role, audited, accepted) = a
        .scope(async || {
            let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
            let role = user.role().await?;
            let mut audited = Vec::new();
            for action in [AuditAction::SignedInWithOneFactor, AuditAction::IssuerAccountLinked] {
                audited.push(
                    AuditRecord::query()
                        .filter(AuditRecord::action.eq(action))
                        .filter(AuditRecord::subject_id.eq(i64::from(user.id)))
                        .exists()
                        .await?,
                );
            }
            let accepted = Invitation::query()
                .filter(Invitation::user_id.eq(user.id))
                .filter(Invitation::accepted_at.is_not_null())
                .exists()
                .await?;
            Ok((user, role, audited, accepted))
        })
        .await?;
    assert!(role.is_none());
    assert_eq!(audited, [true, true]);
    assert!(accepted);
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

    let first = join(&app, &idp, a, "77", "zeven@example.test").await;
    first.assert_redirect_to("/home");
    let known = first.cookie(DEVICE_COOKIE).expect("the device cookie");
    queue.assert_not_pushed::<UnknownDeviceNotice>();

    // The browser of the first sign-in is known.
    let start = start(&app, "zeven@example.test").await;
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
    join(&app, &idp, a, "77", "bestuur@example.test")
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
    let start = start(&app, "bestuur@example.test").await;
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
    join(&app, &idp, a, "88", "kas@example.test")
        .await
        .assert_redirect_to("/home");
    a.scope(async || {
        let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
        give_role(&pen, user.id, Grant::Bestuur).await?;
        Vereniging::require_hardware_key(&pen, true).await
    })
    .await?;

    let start = start(&app, "kas@example.test").await;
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

/// Starts a sign-in of the linked member `lid@example.test`, lets `change` spoil the answer, and
/// asserts that it is refused with nothing made.
async fn refused(
    app: &Application,
    idp: &Idp,
    a: VerenigingId,
    change: impl FnOnce(&HashMap<String, String>) -> (String, Value, String),
) -> laravel::Result<()> {
    let before = users(a).await?;
    let start = start(app, "lid@example.test").await;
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
    join(&app, &idp, a, "1", "lid@example.test")
        .await
        .assert_redirect_to("/home");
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
    join(&app, &idp, a, "5", "vijf@example.test")
        .await
        .assert_redirect_to("/home");
    let start = start(&app, "vijf@example.test").await;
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

// NOTE: ASVS 5.0 6.8.1 and the owner's decision on #707 and #709 (2026-12-18): joining is by
// invitation only, and an e-mail address never links an account.
#[laravel::test]
async fn an_uninvited_subject_makes_no_account_whatever_its_address(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    join(&app, &idp, a, "1", "lid@example.test")
        .await
        .assert_redirect_to("/home");
    let (invited, _) = invite(&app, a, "nieuw@example.test").await?;
    let before = users(a).await?;

    // The sign-in of a linked member comes back as another subject, whatever address it names: that
    // of a passkey account, of an invited user who did not use the link, a new one, or none.
    for (sub, info) in [
        ("2", info("2", "pen@example.test")),
        ("3", info("3", "nieuw@example.test")),
        ("4", info("4", "ander@example.test")),
        ("5", json!({ "sub": "5" })),
    ] {
        let start = start(&app, "lid@example.test").await;
        let request = authorization(&start);
        idp.answer(idp.sign(&claims(sub, &request["nonce"])), info);
        let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
        back.assert_redirect_to("/sign-in");
        assert_reason(&app, &back, "not_invited").await;
        app.get("/home").with_cookies_from(&back).await.assert_redirect();
    }
    assert_eq!(users(a).await?, before);
    for user in [pen.id, invited.id] {
        let row = a.scope(async || User::find_or_fail(user).await).await?;
        assert!(row.issuer_subject.is_none());
    }

    Ok(())
}

// NOTE: ASVS 5.0 6.4.1: the link is used once; OIDC Core 1.0 section 5.7: one subject is one account.
#[laravel::test]
async fn an_invitation_links_one_subject_once(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;

    // The address at the issuer may differ from the invited one.
    let (user, link) = invite(&app, a, "lid@example.test").await?;
    let start = accept_through_issuer(&app, &link).await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("41", &request["nonce"])),
        info("41", "ander-adres@example.test"),
    );
    callback(&app, &start, &format!("code=c&state={}", request["state"]))
        .await
        .assert_redirect_to("/home");
    let linked = a.scope(async || User::find_or_fail(user.id).await).await?;
    assert!(linked.issuer_subject.is_some());
    assert_eq!(a.scope(async || linked.person().await).await?.email, "lid@example.test");
    // The sign-in page finds the account by the invited address.
    sign_in(&app, &idp, "41", "lid@example.test")
        .await
        .assert_redirect_to("/home");

    // The used link starts nothing, and its signature does not cover the issuer's route.
    app.get(&link).await.assert_status(410);
    app.post(link.replacen('?', "/issuer?", 1)).await.assert_forbidden();

    // An invitation of another user cannot take a linked subject, nor link a second one to a user.
    let (_, other) = invite(&app, a, "tweede@example.test").await?;
    let start = accept_through_issuer(&app, &other).await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("41", &request["nonce"])),
        info("41", "ander-adres@example.test"),
    );
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "other_account").await;
    let queue = queue::fake();
    a.scope(async || Invitation::after_reset(&pen, user.id).await).await?;
    let renewed = sent_link(&app, &queue, "lid@example.test").await;
    let start = accept_through_issuer(&app, &renewed).await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("42", &request["nonce"])),
        info("42", "lid@example.test"),
    );
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "other_account").await;
    // Its own subject accepts it.
    let start = accept_through_issuer(&app, &renewed).await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("41", &request["nonce"])),
        info("41", "ander-adres@example.test"),
    );
    callback(&app, &start, &format!("code=c&state={}", request["state"]))
        .await
        .assert_redirect_to("/home");
    app.get(&renewed).await.assert_status(410);

    Ok(())
}

// NOTE: ASVS 5.0 6.4.1: an invitation is accepted once, by its passkey or its issuer account.
#[laravel::test]
async fn an_invitation_used_while_at_the_issuer_links_nothing(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let (user, link) = invite(&app, a, "lid@example.test").await?;
    let first = accept_through_issuer(&app, &link).await;
    let second = accept_through_issuer(&app, &link).await;

    let request = authorization(&first);
    idp.answer(
        idp.sign(&claims("51", &request["nonce"])),
        info("51", "lid@example.test"),
    );
    callback(&app, &first, &format!("code=c&state={}", request["state"]))
        .await
        .assert_redirect_to("/home");
    let request = authorization(&second);
    idp.answer(
        idp.sign(&claims("52", &request["nonce"])),
        info("52", "lid@example.test"),
    );
    let back = callback(&app, &second, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "invitation_used").await;
    let linked = a.scope(async || User::find_or_fail(user.id).await).await?;
    assert!(linked.issuer_subject.is_some());
    sign_in(&app, &idp, "51", "lid@example.test")
        .await
        .assert_redirect_to("/home");
    let back = sign_in(&app, &idp, "52", "lid@example.test").await;
    assert_reason(&app, &back, "not_invited").await;

    Ok(())
}

// NOTE: owner decision on #709 (2026-12-18): an invitation that offers a role gives it when the
// issuer account accepts it; a one-factor sign-in still reaches no role (ASVS 5.0 6.3.3).
#[laravel::test]
async fn an_issuer_account_accepts_an_invitation_into_a_role(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let queue = queue::fake();
    let user = a
        .scope(async || {
            let user = User::register(a, "Bestuur Een", "bestuur@example.test").await?;
            Invitation::from_console(&user, Offer::Role(Grant::Bestuur), "test").await?;
            Ok(user)
        })
        .await?;
    let link = sent_link(&app, &queue, "bestuur@example.test").await;
    let start = accept_through_issuer(&app, &link).await;
    let request = authorization(&start);
    idp.answer(
        idp.sign(&claims("61", &request["nonce"])),
        info("61", "bestuur@example.test"),
    );
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    back.assert_redirect();
    let role = a.scope(async || user.role().await).await?.expect("the role");
    assert_eq!(role.kind, RoleKind::Bestuur);
    // A one-factor role holder without a passkey is sent to add one (#681).
    app.get("/boekingen")
        .with_cookies_from(&back)
        .await
        .assert_redirect_to("/account/passkeys");

    Ok(())
}

#[laravel::test]
async fn an_invitation_of_a_vereniging_without_an_issuer_offers_only_the_passkey(
    app: Application,
) -> laravel::Result<()> {
    let (a, _pen) = vereniging(&app, "A").await?;
    let (_, link) = invite(&app, a, "lid@example.test").await?;
    let page = app.get(&link).await;
    assert_eq!(page.assert_ok().assert_inertia().prop("issuer"), Some(&Value::Null));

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
    join(&app, &idp, a, "61", "lid@gmail.com")
        .await
        .assert_redirect_to("/home");

    let posted = app.post("/sign-in").form([("email", "Lid@Gmail.com")]).await;
    let request = authorization(&posted);
    assert_eq!(request["client_id"], CLIENT_ID);

    Ok(())
}
