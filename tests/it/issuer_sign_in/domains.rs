// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The proven domains that route an address to its issuer, and the vereniging's own sign-in link.

use super::*;

// NOTE: auth-security: a generic issuer admits a first sign-in only at a proven domain, with the
// address verified by the issuer.
#[laravel::test]
async fn a_generic_issuer_admits_only_verified_addresses_at_a_proven_domain(app: Application) -> laravel::Result<()> {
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
    let before = users(a).await?;

    let mut verified = info("3", "drie@vereniging.example.test");
    verified["email_verified"] = json!(true);
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("3", &request["nonce"])), verified.clone());
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "not_admitted").await;
    assert_eq!(users(a).await?, before);

    let domain = a
        .scope(async || SignInDomain::add(&pen, "vereniging.example.test").await)
        .await?;
    dns.set(&domain.record_name(), &domain.record_value());
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);

    let mut unverified = verified.clone();
    unverified["email_verified"] = json!(false);
    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("3", &request["nonce"])), unverified);
    let back = callback(&app, &start, &format!("code=c&state={}", request["state"])).await;
    assert_reason(&app, &back, "not_admitted").await;
    assert_eq!(users(a).await?, before);

    let start = app.get("/v/a").await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims("3", &request["nonce"])), verified);
    callback(&app, &start, &format!("code=c&state={}", request["state"]))
        .await
        .assert_redirect_to("/home");
    assert_eq!(users(a).await?, before + 1);

    Ok(())
}

/// TXT records a test sets.
#[derive(Default)]
struct FakeDns {
    records: Mutex<HashMap<String, Vec<String>>>,
}

impl FakeDns {
    fn set(&self, name: &str, value: &str) {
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

    let passkey = |response: TestResponse| {
        response.assert_invalid_messages(&[("email", "noAccount")]);
    };
    // Unproven: no account.
    passkey(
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
    // Another domain, and an unknown address at no domain, have no account.
    passkey(app.post("/sign-in").form([("email", "wie@elders.example.test")]).await);
    passkey(app.post("/sign-in").form([("email", "wie@gmail.com")]).await);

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
    passkey(
        app.post("/sign-in")
            .form([("email", "wie@vereniging.example.test")])
            .await,
    );

    Ok(())
}

#[laravel::test]
async fn a_public_mail_domain_never_routes(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;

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

// NOTE: owner, 2026-12-18 (#707): the link of a vereniging is a redirect to its issuer, no page.
#[laravel::test]
async fn the_link_of_a_vereniging_without_an_issuer_is_not_found(app: Application) -> laravel::Result<()> {
    let http = fake();
    vereniging(&app, "A").await?;

    app.get("/v/a").await.assert_not_found();
    http.assert_not_sent(|request| !request.url().starts_with(&openbao()));

    Ok(())
}

#[laravel::test]
async fn removing_the_issuer_ends_its_link(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;
    connect(&app, a, &pen).await;
    authorization(&app.get("/v/a").await);

    as_user(app.delete(format!("{SETTINGS}/issuer")), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);
    app.get("/v/a").await.assert_not_found();
    let roles = a.scope(async || Role::current().count().await).await?;
    assert_eq!(roles, 1);

    Ok(())
}
