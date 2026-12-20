// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The proven domains that route an address to its issuer, and the vereniging's own sign-in link.

use super::*;

// NOTE: owner decision on #707 and #709 (2026-12-18): joining is by invitation only, so a verified
// address at a proven domain makes no account either; the invitation links a generic issuer's account
// as it does a Congressus one.
#[laravel::test]
async fn a_generic_issuer_admits_only_an_invited_account_even_at_a_proven_domain(
    app: Application,
) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let dns = Arc::new(FakeDns::default());
    app.swap_as(Arc::clone(&dns) as Arc<dyn Dns>);
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    a.scope(async || {
        let mut issuer = Issuer::of(a).await?.expect("an issuer");
        update!(issuer {
            kind: IssuerKind::Generic
        })
        .await
        .map(drop)
    })
    .await?;
    let domain = a
        .scope(async || SignInDomain::add(&pen, "vereniging.example.test").await)
        .await?;
    dns.set(&domain.record_name(), &domain.record_value());
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    let before = users(a).await?;

    let mut verified = info("3", "drie@vereniging.example.test");
    verified["email_verified"] = json!(true);
    let start = start(&app, "drie@vereniging.example.test").await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("3", &request["nonce"])), verified);
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "not_invited").await;
    assert_eq!(users(a).await?, before);

    join(&app, &idp, a, "3", "drie@vereniging.example.test")
        .await
        .assert_redirect_to("/home");
    assert_eq!(users(a).await?, before + 1);

    Ok(())
}

/// TXT records a test sets.
#[derive(Default)]
pub(super) struct FakeDns {
    records: Mutex<HashMap<String, Vec<String>>>,
}

impl FakeDns {
    pub(super) fn set(&self, name: &str, value: &str) {
        self.records
            .lock()
            .expect("the records")
            .entry(name.to_owned())
            .or_default()
            .push(value.to_owned());
    }
}

impl Dns for FakeDns {
    fn txt<'a>(&'a self, name: &'a str) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<String>>> + Send + 'a>> {
        let found = self
            .records
            .lock()
            .expect("the records")
            .get(name)
            .cloned()
            .unwrap_or_default();
        Box::pin(async move { Ok(found) })
    }
}

// NOTE: ASVS 5.0 6.8.1: a domain routes an address the lookup does not know only after its TXT proof,
// for one vereniging; every other unknown address is refused (owner, 2026-12-18, #707).
#[laravel::test]
async fn a_proven_domain_routes_the_e_mail_page_to_its_issuer(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let dns = Arc::new(FakeDns::default());
    app.swap_as(Arc::clone(&dns) as Arc<dyn Dns>);
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connect(&app, a, &pen_a).await;
    make_generic(a).await?;
    connect(&app, b, &pen_b).await;
    make_generic(b).await?;

    as_user(
        app.post(format!("{SETTINGS}/domains"))
            .form([("domain", "Vereniging.Example.Test")]),
        a,
        &pen_a,
    )
    .await
    .assert_redirect_to(SETTINGS);
    let domain = a.scope(async || SignInDomain::query().first_or_fail().await).await?;
    assert_eq!(domain.domain, "vereniging.example.test");

    // An address the domain does not route gets the page every address gets.
    let methods = |response: TestResponse| {
        response.assert_redirect_to("/sign-in/methods");
    };
    // Unproven: no route.
    methods(
        app.post("/sign-in")
            .form([("email", "wie@vereniging.example.test")])
            .await,
    );
    // A record without the token proves nothing.
    dns.set(&domain.record_name(), "opencash-domain-verification=wrong");
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen_a)
        .await
        .assert_redirect_back_with_errors(&["domain"]);
    dns.set(&domain.record_name(), &domain.record_value());
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen_a)
        .await
        .assert_redirect_to(SETTINGS);

    let routed = app
        .post("/sign-in")
        .form([("email", "wie@vereniging.example.test")])
        .await;
    authorization(&routed);
    // Another domain, and an address at a public domain, have no route.
    methods(app.post("/sign-in").form([("email", "wie@elders.example.test")]).await);
    methods(app.post("/sign-in").form([("email", "wie@gmail.com")]).await);

    // Another vereniging cannot take the proven domain, even with the same record.
    let taken = b
        .scope(async || SignInDomain::add(&pen_b, "vereniging.example.test").await)
        .await?;
    dns.set(&taken.record_name(), &taken.record_value());
    as_user(app.put(format!("{SETTINGS}/domains/{}", taken.id)), b, &pen_b)
        .await
        .assert_redirect_back_with_errors(&["domain"]);

    // A removed domain routes no more.
    as_user(app.delete(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen_a)
        .await
        .assert_redirect_to(SETTINGS);
    methods(
        app.post("/sign-in")
            .form([("email", "wie@vereniging.example.test")])
            .await,
    );

    Ok(())
}

// NOTE: owner, 2026-12-20 (#1261): a Congressus member signs in with an own account at any address,
// so only a generic issuer takes a domain, and none without an issuer.
#[laravel::test]
async fn only_a_generic_issuer_takes_a_domain(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    let add = || {
        as_user(
            app.post(format!("{SETTINGS}/domains"))
                .form([("domain", "vereniging.example.test")]),
            a,
            &pen,
        )
    };

    add().await.assert_redirect_back_with_errors(&["domain"]);
    connect(&app, a, &pen).await;
    add().await.assert_redirect_back_with_errors(&["domain"]);
    assert_eq!(a.scope(async || SignInDomain::query().count().await).await?, 0);
    make_generic(a).await?;
    add().await.assert_redirect_to(SETTINGS);

    Ok(())
}

#[laravel::test]
async fn a_public_mail_domain_never_routes(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    make_generic(a).await?;

    for domain in ["gmail.com", "Outlook.com", "icloud.com.", "not a domain", "localhost"] {
        as_user(
            app.post(format!("{SETTINGS}/domains")).form([("domain", domain)]),
            a,
            &pen,
        )
        .await
        .assert_redirect_back_with_errors(&["domain"]);
    }
    assert_eq!(a.scope(async || SignInDomain::query().count().await).await?, 0);

    Ok(())
}

// NOTE: owner, 2026-12-18 (#707, #709): no vereniging has a sign-in link of its own; the sign-in page
// and the invitation lead to its issuer.
#[laravel::test]
async fn no_vereniging_has_a_sign_in_link_of_its_own(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;

    app.get("/v/a").await.assert_not_found();
    http.assert_not_sent(|request| request.url().contains("/oauth/"));

    Ok(())
}

#[laravel::test]
async fn removing_the_issuer_ends_the_invitations_way_to_it(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    let (_, link) = invite(&app, a, "lid@example.test").await?;
    let page = app.get(&link).await;
    let action = page.assert_inertia().prop("issuer").expect("the issuer button")["action"]
        .as_str()
        .expect("the button's address")
        .trim_start_matches(&app_url())
        .to_owned();

    as_user(app.delete(format!("{SETTINGS}/issuer")), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    let page = app.get(&link).await;
    assert_eq!(page.assert_ok().assert_inertia().prop("issuer"), Some(&Value::Null));
    app.post(action).with_cookies_from(&page).await.assert_not_found();
    let roles = a.scope(async || Role::current().count().await).await?;
    assert_eq!(roles, 1);

    Ok(())
}
