// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Connecting a vereniging's issuer: discovery, its checks, and who may connect or see it.

use super::*;

#[laravel::test]
async fn connects_a_congressus_issuer_from_its_discovery_document(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;

    connect(&app, a, &pen).await;

    let issuer = a.scope(async || Issuer::of(a).await).await?.expect("an issuer");
    assert_eq!(issuer.kind, IssuerKind::Congressus);
    assert_eq!(issuer.issuer, ISSUER);
    assert_eq!(issuer.token_endpoint, format!("{ISSUER}/oauth/token"));
    assert!(
        !issuer
            .client_secret
            .windows(SECRET.len())
            .any(|part| part == SECRET.as_bytes())
    );
    assert_eq!(a.scope(async || issuer.secret().await).await?, SECRET);
    http.assert_sent(|request| request.url() == format!("{ISSUER}/.well-known/openid-configuration"));
    let audited = a
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(AuditAction::IssuerConnected))
                .exists()
                .await
        })
        .await?;
    assert!(audited);

    // NOTE: ASVS 5.0 6.4.x and auth-security: the secret is write-only; the page never carries it.
    let page = as_user(app.get(SETTINGS), a, &pen).await;
    page.assert_ok();
    assert!(!page.text().contains(SECRET));
    assert_eq!(
        page.assert_inertia().prop("issuer").expect("the issuer")["issuer"],
        ISSUER
    );

    Ok(())
}

// NOTE: OpenID Connect Discovery 1.0 section 4.3: the issuer must serve the document that names it.
#[laravel::test]
async fn refuses_a_document_served_on_another_host_than_its_issuer(app: Application) -> laravel::Result<()> {
    let mut elsewhere = discovery();
    elsewhere["issuer"] = json!("https://other.example.test");
    let http = fake()
        .with(
            "www.vereniging.example.test/.well-known/openid-configuration",
            elsewhere,
        )
        .with("other.example.test/.well-known/openid-configuration", 404);
    let (a, pen) = vereniging(&app, "A").await?;

    as_user(
        app.put(format!("{SETTINGS}/issuer")).form([
            ("provider", "congressus"),
            ("address", "https://www.vereniging.example.test"),
            ("client_id", CLIENT_ID),
            ("client_secret", SECRET),
        ]),
        a,
        &pen,
    )
    .await
    .assert_redirect_back_with_errors(&["address"]);

    http.assert_sent(|request| request.url() == "https://other.example.test/.well-known/openid-configuration");
    assert!(a.scope(async || Issuer::of(a).await).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn refuses_a_document_whose_issuer_names_yet_another_one(app: Application) -> laravel::Result<()> {
    let mut first = discovery();
    first["issuer"] = json!("https://other.example.test");
    let mut second = discovery();
    second["issuer"] = json!("https://third.example.test");
    let _http = fake()
        .with("www.vereniging.example.test/.well-known/openid-configuration", first)
        .with("other.example.test/.well-known/openid-configuration", second);
    let (a, pen) = vereniging(&app, "A").await?;

    as_user(
        app.put(format!("{SETTINGS}/issuer")).form([
            ("provider", "congressus"),
            ("address", "www.vereniging.example.test"),
            ("client_id", CLIENT_ID),
            ("client_secret", SECRET),
        ]),
        a,
        &pen,
    )
    .await
    .assert_redirect_back_with_errors(&["address"]);
    assert!(a.scope(async || Issuer::of(a).await).await?.is_none());

    Ok(())
}

// NOTE: auth-security, SSRF: only https on a host name; no request goes out for any other address.
#[laravel::test]
async fn fetches_nothing_from_an_address_that_is_not_https_on_a_host_name(app: Application) -> laravel::Result<()> {
    let http = fake();
    let (a, pen) = vereniging(&app, "A").await?;

    for address in [
        "http://leden.example.test",
        "https://127.0.0.1",
        "https://[::1]",
        "https://169.254.169.254/latest",
        "https://user:pw@leden.example.test",
    ] {
        as_user(
            app.put(format!("{SETTINGS}/issuer")).form([
                ("provider", "generic"),
                ("address", address),
                ("client_id", CLIENT_ID),
                ("client_secret", SECRET),
            ]),
            a,
            &pen,
        )
        .await
        .assert_redirect_back_with_errors(&["address"]);
    }
    http.assert_not_sent(|request| !request.url().starts_with(&openbao()));

    Ok(())
}

// NOTE: RFC 8725 section 3.1 and #80: an issuer that offers only HS256 or `none` cannot connect.
#[laravel::test]
async fn refuses_an_issuer_without_an_accepted_algorithm_or_pkce(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let mut hs = discovery();
    hs["id_token_signing_alg_values_supported"] = json!(["HS256", "none"]);
    let mut plain = discovery();
    plain["code_challenge_methods_supported"] = json!(["plain"]);
    let mut implicit = discovery();
    implicit["response_types_supported"] = json!(["id_token"]);

    for document in [hs, plain, implicit] {
        let _http = fake().with("leden.example.test/.well-known/openid-configuration", document);
        as_user(
            app.put(format!("{SETTINGS}/issuer")).form([
                ("provider", "congressus"),
                ("address", ISSUER),
                ("client_id", CLIENT_ID),
                ("client_secret", SECRET),
            ]),
            a,
            &pen,
        )
        .await
        .assert_redirect_back_with_errors(&["address"]);
    }
    assert!(a.scope(async || Issuer::of(a).await).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_first_connection_needs_its_secret(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen) = vereniging(&app, "A").await?;

    as_user(
        app.put(format!("{SETTINGS}/issuer")).form([
            ("provider", "congressus"),
            ("address", ISSUER),
            ("client_id", CLIENT_ID),
            ("client_secret", ""),
        ]),
        a,
        &pen,
    )
    .await
    .assert_redirect_back_with_errors(&["client_secret"]);
    assert!(a.scope(async || Issuer::of(a).await).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_connects_an_issuer_or_a_domain(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let cast = Cast::new(&app, "A").await?;
    let form = [
        ("provider", "congressus"),
        ("address", ISSUER),
        ("client_id", CLIENT_ID),
        ("client_secret", SECRET),
    ];

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.put(format!("{SETTINGS}/issuer")).form(form), cast.id, actor)
            .await
            .assert_forbidden();
        as_user(
            app.post(format!("{SETTINGS}/domains"))
                .form([("domain", "vereniging.example.test")]),
            cast.id,
            actor,
        )
        .await
        .assert_forbidden();
        as_user(app.delete(format!("{SETTINGS}/issuer")), cast.id, actor)
            .await
            .assert_forbidden();
    }
    for reader in [&cast.kascommissie, &cast.lid] {
        as_user(app.get(SETTINGS), cast.id, reader).await.assert_forbidden();
    }
    as_user(app.get(SETTINGS), cast.id, &cast.bestuurslid).await.assert_ok();
    assert!(cast.id.scope(async || Issuer::of(cast.id).await).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn another_vereniging_never_sees_or_changes_the_issuer_or_domains(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connect(&app, a, &pen_a).await;
    make_generic(a).await?;
    let domain = a
        .scope(async || SignInDomain::add(&pen_a, "vereniging.example.test").await)
        .await?;

    let page = as_user(app.get(SETTINGS), b, &pen_b).await;
    assert_eq!(page.assert_inertia().prop("issuer"), Some(&Value::Null));
    assert_eq!(page.assert_inertia().prop("domains"), Some(&json!([])));
    as_user(app.put(format!("{SETTINGS}/domains/{}", domain.id)), b, &pen_b)
        .await
        .assert_not_found();
    as_user(app.delete(format!("{SETTINGS}/domains/{}", domain.id)), b, &pen_b)
        .await
        .assert_not_found();
    assert!(a.scope(async || Issuer::of(a).await).await?.is_some());

    Ok(())
}
