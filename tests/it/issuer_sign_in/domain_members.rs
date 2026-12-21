// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The switch of a proven domain (#995): "Iedereen met een @domein-account mag declaraties
//! indienen" lets every account a generic issuer vouches for at the domain sign in without an
//! invitation, as a user without a role; off by default, and off ends those sessions.

use app::models::{Admission, IssuerGrant, McpGrant};

use super::domains::FakeDns;
use super::*;
use crate::mcp_server::{connect as connect_mcp, scopes as mcp_scopes};
use crate::passkey_resets::with_passkey;
use crate::sign_in::{Authenticator, signed_in};

const DOMAIN: &str = "vereniging.example.test";

/// Connects a generic issuer for `vereniging`, proves `DOMAIN` and returns the domain.
async fn proven(app: &Application, vereniging: VerenigingId, pen: &User) -> laravel::Result<SignInDomain> {
    let dns = Arc::new(FakeDns::default());
    app.swap_as(Arc::clone(&dns) as Arc<dyn Dns>);
    connect(app, vereniging, pen).await;
    vereniging
        .scope(async || {
            let mut issuer = Issuer::of(vereniging).await?.expect("an issuer");
            update!(issuer {
                kind: IssuerKind::Generic
            })
            .await
            .map(drop)
        })
        .await?;
    let domain = vereniging.scope(async || SignInDomain::add(pen, DOMAIN).await).await?;
    dns.set(&domain.record_name(), &domain.record_value());
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), vereniging, pen)
        .await
        .assert_redirect_to(SETTINGS);

    Ok(domain)
}

fn members_of(domain: &SignInDomain) -> String {
    format!("{SETTINGS}/domains/{}/members", domain.id)
}

/// Signs in at the issuer as `sub` with an ID token that carries `email` and the `extra` claims.
async fn sign_in_with(app: &Application, idp: &Idp, sub: &str, email: &str, extra: Value) -> TestResponse {
    let start = start(app, email).await;
    let request = authorization(&start);
    let mut token = claims(sub, &request["nonce"]);
    token["email"] = json!(email);
    for (name, value) in extra.as_object().expect("claims") {
        token[name] = value.clone();
    }
    idp.answer(idp.sign(&token), info(sub, email));
    callback(app, &start, &format!("code=c&state={}", request["state"])).await
}

async fn user_at(vereniging: VerenigingId, email: &str) -> laravel::Result<Option<User>> {
    let accounts = User::signing_in(email).await?;
    Ok(accounts.into_iter().find(|user| user.vereniging_id == vereniging))
}

// NOTE: decision on #995 (owner, 2026-12-19 and 2026-12-20); ASVS 5.0 6.8.1, OIDC Core 1.0 section 5.1:
// on, an address the issuer vouches for at the proven domain gets a user without a role and no mail.
#[laravel::test]
async fn a_vouched_account_at_a_proven_domain_signs_in_once_the_switch_is_on(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    let domain = proven(&app, a, &pen).await?;
    let page = as_user(app.get(SETTINGS), a, &pen).await;
    assert_eq!(
        page.assert_inertia().prop("domains").expect("domains")[0]["membersSignIn"],
        false
    );
    let before = users(a).await?;

    // Off by default: the invitation is the way in.
    let back = sign_in_with(
        &app,
        &idp,
        "g1",
        "een@vereniging.example.test",
        json!({ "email_verified": true }),
    )
    .await;
    assert_reason(&app, &back, "not_invited").await;
    assert_eq!(users(a).await?, before);

    as_user(app.put(members_of(&domain)).json(json!({ "sign_in": true })), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    let queue = queue::fake();
    let mail = mail::fake();
    sign_in_with(
        &app,
        &idp,
        "g1",
        "een@vereniging.example.test",
        json!({ "email_verified": true }),
    )
    .await
    .assert_redirect_to("/home");
    let een = user_at(a, "een@vereniging.example.test").await?.expect("a user");
    assert_eq!(een.admitted_by, Admission::Domain);
    assert_eq!(een.sign_in_domain_id, Some(domain.id));
    assert!(queue.pushed::<SendInvitation>().is_empty());
    mail.assert_nothing_sent();
    let roles = a
        .scope(async || Role::current().filter(Role::user_id.eq(een.id)).count().await)
        .await?;
    assert_eq!(roles, 0);

    // The next sign-in finds the same user by issuer and `sub`.
    sign_in_with(&app, &idp, "g1", "een@vereniging.example.test", json!({}))
        .await
        .assert_redirect_to("/home");
    assert_eq!(users(a).await?, before + 1);

    Ok(())
}

// NOTE: ASVS 5.0 6.8.1: the address counts only when the issuer vouches for it, by `email_verified`,
// Google's `hd` equal to the domain, or Entra ID's `xms_edov` (optional claims reference).
#[laravel::test]
async fn only_an_address_the_issuer_vouches_for_gets_in(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    let domain = proven(&app, a, &pen).await?;
    as_user(app.put(members_of(&domain)).json(json!({ "sign_in": true })), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);

    for (sub, extra) in [
        ("n1", json!({})),
        ("n2", json!({ "email_verified": false })),
        ("n3", json!({ "hd": "elders.example.test" })),
        ("n4", json!({ "xms_edov": false })),
        ("n5", json!({ "xms_edov": "true" })),
    ] {
        let email = format!("{sub}@vereniging.example.test");
        let back = sign_in_with(&app, &idp, sub, &email, extra).await;
        assert_reason(&app, &back, "not_invited").await;
        assert!(user_at(a, &email).await?.is_none(), "{sub}");
    }
    for (sub, extra) in [
        ("y1", json!({ "email_verified": true })),
        ("y2", json!({ "hd": DOMAIN })),
        ("y3", json!({ "xms_edov": true })),
    ] {
        let email = format!("{sub}@vereniging.example.test");
        sign_in_with(&app, &idp, sub, &email, extra)
            .await
            .assert_redirect_to("/home");
        assert!(user_at(a, &email).await?.is_some(), "{sub}");
    }
    // Through "Inloggen via je vereniging", a vouched address at a domain the vereniging did not
    // prove gets nothing.
    let start = pick(&app, a).await;
    let request = authorization(&start);
    let mut token = claims("z1", &request["nonce"]);
    token["email"] = json!("z1@elders.example.test");
    token["email_verified"] = json!(true);
    idp.answer(idp.sign(&token), info("z1", "z1@elders.example.test"));
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "not_invited").await;

    Ok(())
}

// NOTE: ASVS 5.0 6.8.1: an address that a user of the vereniging already has links nothing; that
// user joins through their own invitation.
#[laravel::test]
async fn the_switch_never_links_an_existing_account_by_its_address(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    let domain = proven(&app, a, &pen).await?;
    as_user(app.put(members_of(&domain)).json(json!({ "sign_in": true })), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    invite(&app, a, "twee@vereniging.example.test").await?;
    let before = users(a).await?;

    let back = sign_in_with(
        &app,
        &idp,
        "g2",
        "twee@vereniging.example.test",
        json!({ "email_verified": true }),
    )
    .await;
    assert_reason(&app, &back, "other_account").await;
    assert_eq!(users(a).await?, before);

    Ok(())
}

// NOTE: ASVS 5.0 7.4.2: switching off, or removing the domain, ends the sessions the switch allowed;
// a role holder keeps access.
#[laravel::test]
async fn off_or_removed_ends_the_sessions_but_not_roles(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    let domain = proven(&app, a, &pen).await?;
    let on = || app.put(members_of(&domain)).json(json!({ "sign_in": true }));
    as_user(on(), a, &pen).await.assert_redirect_to(SETTINGS);
    let verified = || json!({ "email_verified": true });
    let een = sign_in_with(&app, &idp, "g1", "een@vereniging.example.test", verified()).await;
    een.assert_redirect_to("/home");
    let twee = sign_in_with(&app, &idp, "g2", "twee@vereniging.example.test", verified()).await;
    twee.assert_redirect_to("/home");
    let holder = user_at(a, "twee@vereniging.example.test").await?.expect("Twee");
    a.scope(async || give_role(&pen, holder.id, Grant::Bestuur).await.map(drop))
        .await?;

    let _queue = queue::fake();
    as_user(app.put(members_of(&domain)).json(json!({ "sign_in": false })), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    app.get("/home")
        .with_cookies_from(&een)
        .await
        .assert_redirect_to("/sign-in");
    app.get("/home").with_cookies_from(&twee).await.assert_ok();
    let back = sign_in_with(&app, &idp, "g1", "een@vereniging.example.test", verified()).await;
    assert_reason(&app, &back, "no_access").await;

    // On again, then the domain goes: the access goes with it.
    as_user(on(), a, &pen).await.assert_redirect_to(SETTINGS);
    let een = sign_in_with(&app, &idp, "g1", "een@vereniging.example.test", verified()).await;
    een.assert_redirect_to("/home");
    as_user(app.delete(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    app.get("/home")
        .with_cookies_from(&een)
        .await
        .assert_redirect_to("/sign-in");
    let left = user_at(a, "een@vereniging.example.test")
        .await?
        .expect("Een stays a user");
    assert_eq!(left.sign_in_domain_id, None);
    assert!(!a.scope(async || left.admitted().await).await?);

    Ok(())
}

// NOTE: the Congressus issuer lets members in through the member list; the domain switch admits
// nobody there.
#[laravel::test]
async fn a_congressus_issuer_ignores_the_switch(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    let domain = proven(&app, a, &pen).await?;
    as_user(app.put(members_of(&domain)).json(json!({ "sign_in": true })), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    a.scope(async || {
        let mut issuer = Issuer::of(a).await?.expect("an issuer");
        update!(issuer {
            kind: IssuerKind::Congressus
        })
        .await
        .map(drop)
    })
    .await?;

    // The domain no longer routes to the issuer (owner, 2026-12-20, #1261).
    app.post("/sign-in")
        .form([("email", "lid@vereniging.example.test")])
        .await
        .assert_redirect_to("/sign-in/methods");

    // Through the list, an unsynced account at the domain is still not admitted.
    let start = pick(&app, a).await;
    let request = authorization(&start);
    let mut vouched = claims("77", &request["nonce"]);
    vouched["email"] = json!("lid@vereniging.example.test");
    vouched["email_verified"] = json!(true);
    idp.answer(idp.sign(&vouched), info("77", "lid@vereniging.example.test"));
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "not_invited").await;
    assert!(user_at(a, "lid@vereniging.example.test").await?.is_none());

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_switches_a_domain(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let cast = Cast::new(&app, "A").await?;
    let domain = proven(&app, cast.id, &cast.pen).await?;
    let (b, other) = vereniging(&app, "B").await?;

    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(
            app.put(members_of(&domain)).json(json!({ "sign_in": true })),
            cast.id,
            user,
        )
        .await
        .assert_forbidden();
    }
    // Another vereniging's penningmeester does not reach A's domain.
    as_user(app.put(members_of(&domain)).json(json!({ "sign_in": true })), b, &other)
        .await
        .assert_not_found();
    // A body without the switch is refused.
    as_user(app.put(members_of(&domain)).json(json!({})), cast.id, &cast.pen)
        .await
        .assert_status(422);
    let kept = cast
        .id
        .scope(async || SignInDomain::find_or_fail(domain.id).await)
        .await?;
    assert!(!kept.members_sign_in);

    Ok(())
}

/// Proves `DOMAIN` for a new vereniging A with its switch on, signs `een@` in at the issuer, with
/// or without a refresh token, and gives that member a passkey; returns A, its penningmeester, the
/// member and the passkey.
async fn member_with_passkey(
    app: &Application,
    idp: &Idp,
    refresh: bool,
) -> laravel::Result<(VerenigingId, User, User, Authenticator)> {
    let (a, pen) = vereniging(app, "A").await?;
    let domain = proven(app, a, &pen).await?;
    as_user(app.put(members_of(&domain)).json(json!({ "sign_in": true })), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    issuer_sign_in(app, idp, refresh).await.assert_redirect_to("/home");
    let een = user_at(a, EEN).await?.expect("a user");
    let passkey = with_passkey(a, &een).await?;

    Ok((a, pen, een, passkey))
}

const EEN: &str = "een@vereniging.example.test";

/// Signs `EEN` in at the issuer, which vouches for the address and gives a refresh token or none.
async fn issuer_sign_in(app: &Application, idp: &Idp, refresh: bool) -> TestResponse {
    let start = start(app, EEN).await;
    let request = authorization(&start);
    let mut token = claims("g1", &request["nonce"]);
    token["email"] = json!(EEN);
    token["email_verified"] = json!(true);
    idp.answer(idp.sign(&token), info("g1", EEN));
    if !refresh {
        idp.withhold_refresh_token();
    }
    callback(app, &start, &format!("code=c&state={}", request["state"])).await
}

/// Signs in with `passkey`, its counter moved on as an authenticator does.
async fn with_the_passkey(app: &Application, passkey: &mut Authenticator) -> TestResponse {
    passkey.counter += 1;
    signed_in(app, "/sign-in/passkey", passkey, UP | UV).await
}

async fn grant_count(vereniging: VerenigingId) -> laravel::Result<u64> {
    vereniging.scope(async || IssuerGrant::query().count().await).await
}

// NOTE: decision on #1350 (owner, 2026-12-21) and ASVS 5.0 7.4.2: for a member a proven domain let in,
// the issuer's word decides access, also with a passkey. The kept refresh token is asked for as long
// as the passkey lasts, and the issuer's refusal ends every session, the MCP grant and the passkey.
#[laravel::test]
async fn a_domain_member_the_issuer_disables_loses_the_passkey_and_every_session(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (b, other) = vereniging(&app, "B").await?;
    let (a, pen, een, mut passkey) = member_with_passkey(&app, &idp, true).await?;

    // Past the session time the passkey still keeps the grant, and the issuer still admits the member.
    app.travel((9 * 3600).seconds());
    IssuerGrant::check_due().await?;
    assert_eq!(grant_count(a).await?, 1);
    let session = with_the_passkey(&app, &mut passkey).await;
    session.assert_authenticated();
    app.get("/home").with_cookies_from(&session).await.assert_ok();
    connect_mcp(a, &een, mcp_scopes("declaraties")).await?;

    idp.answer_refresh(400, json!({ "error": "invalid_grant" }));
    app.travel(241.seconds());
    IssuerGrant::check_due().await?;

    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/sign-in");
    with_the_passkey(&app, &mut passkey)
        .await
        .assert_invalid_messages(&[("credential", "issuerWithdrawn")])
        .assert_guest();
    let grant = a
        .scope(async || McpGrant::query().filter(McpGrant::user_id.eq(een.id)).first().await)
        .await?
        .expect("the MCP grant");
    assert!(grant.revoked_at.is_some());
    // Nobody else is touched: not the penningmeester, not another vereniging's member.
    as_user(app.get("/home"), a, &pen).await.assert_ok();
    as_user(app.get("/home"), b, &other).await.assert_ok();

    // A new sign-in at the issuer, which admits the member again, lets the passkey in again.
    idp.answer_refresh(
        200,
        json!({ "access_token": "synthetic-access-2", "token_type": "bearer", "expires_in": 240 }),
    );
    issuer_sign_in(&app, &idp, true).await.assert_redirect_to("/home");
    with_the_passkey(&app, &mut passkey).await.assert_authenticated();

    Ok(())
}

// NOTE: decision on #1350 (owner, 2026-12-21) and ASVS 5.0 7.4.2 (#1437): without a refresh token
// OpenCash never hears the issuer's refusal, so the member stays signed in for one session time after
// the issuer last vouched: a passkey session ends at its next request after that, the passkey waits,
// and a sign-in there starts that time again.
#[laravel::test]
async fn without_a_refresh_token_the_member_waits_for_the_issuer_after_a_session_time(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, _, _, mut passkey) = member_with_passkey(&app, &idp, false).await?;
    assert_eq!(grant_count(a).await?, 0);

    app.travel((7 * 3600).seconds());
    let session = with_the_passkey(&app, &mut passkey).await;
    session.assert_authenticated();
    for _ in 0..2 {
        app.travel((29 * 60).seconds());
        app.get("/home").with_cookies_from(&session).await.assert_ok();
    }

    // Eight hours and a minute after the issuer vouched; the passkey session itself is only an hour old.
    app.travel((3 * 60).seconds());
    app.get("/home")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/sign-in");
    with_the_passkey(&app, &mut passkey)
        .await
        .assert_invalid_messages(&[("credential", "issuerConfirm")])
        .assert_guest();

    let session = issuer_sign_in(&app, &idp, false).await;
    session.assert_redirect_to("/home");
    app.get("/home").with_cookies_from(&session).await.assert_ok();
    with_the_passkey(&app, &mut passkey).await.assert_authenticated();

    Ok(())
}

// NOTE: decision on #1350 (owner, 2026-12-21): a role is given by a person, and so is an invitation;
// the issuer's word does not decide their passkey.
#[laravel::test]
async fn the_issuer_does_not_decide_the_passkey_of_a_role_holder_or_an_invited_member(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen, een, mut passkey) = member_with_passkey(&app, &idp, false).await?;
    a.scope(async || give_role(&pen, een.id, Grant::Bestuur).await.map(drop))
        .await?;
    app.travel((9 * 3600).seconds());
    let session = with_the_passkey(&app, &mut passkey).await;
    session.assert_authenticated();
    app.get("/home").with_cookies_from(&session).await.assert_ok();

    join(&app, &idp, a, "i1", "uitgenodigd@example.test")
        .await
        .assert_redirect_to("/home");
    let invited = user_at(a, "uitgenodigd@example.test").await?.expect("the invited user");
    let mut invited_passkey = with_passkey(a, &invited).await?;
    idp.answer_refresh(400, json!({ "error": "invalid_grant" }));
    app.travel(241.seconds());
    IssuerGrant::check_due().await?;
    let session = with_the_passkey(&app, &mut invited_passkey).await;
    session.assert_authenticated();
    app.get("/home").with_cookies_from(&session).await.assert_ok();

    Ok(())
}

// NOTE: decision on #1350 (owner, 2026-12-21): the sign-in again before a first passkey keeps the
// issuer's refresh token, as an MCP consent's does, so the issuer is asked for as long as the
// passkey lasts; a role holder's keeps none.
#[laravel::test]
async fn the_sign_in_again_for_a_first_passkey_keeps_the_refresh_token(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    let domain = proven(&app, a, &pen).await?;
    as_user(app.put(members_of(&domain)).json(json!({ "sign_in": true })), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    let session = issuer_sign_in(&app, &idp, false).await;
    session.assert_redirect_to("/home");
    assert_eq!(grant_count(a).await?, 0);

    let start = app
        .post("/account/passkeys/issuer")
        .with_cookies_from(&session)
        .json(json!({}))
        .await;
    let request = authorization(&start);
    let mut token = claims("g1", &request["nonce"]);
    token["email"] = json!(EEN);
    idp.answer(idp.sign(&token), info("g1", EEN));
    callback(&app, &start, &format!("code=c2&state={}", request["state"]))
        .await
        .assert_redirect_to("/account/passkeys");
    assert_eq!(grant_count(a).await?, 1);

    Ok(())
}
