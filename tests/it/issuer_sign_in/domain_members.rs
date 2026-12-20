// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The switch of a proven domain (#995): "Iedereen met een @domein-account mag declaraties
//! indienen" lets every account a generic issuer vouches for at the domain sign in without an
//! invitation, as a user without a role; off by default, and off ends those sessions.

use app::models::Admission;

use super::domains::FakeDns;
use super::*;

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
