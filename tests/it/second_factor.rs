// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The passkey a role holder gives as the second factor after a sign-in through the issuer that
//! proved one factor, what a one-factor session reaches, and the notice of a failed second factor.

use std::collections::BTreeSet;

use app::mail::{FailedSecondFactorMail, FailedSecondFactorNotice};
use app::models::{AuditAction, AuditRecord, Boekjaar, Grant, User, VerenigingId};
use laravel::mail;
use laravel::queue;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::{Value, json};

use crate::database::check_now;
use crate::declaraties::{account, last, post, submit};
use crate::issuer_sign_in::link::{founder, linked};
use crate::issuer_sign_in::{Idp, authorization, callback, claims, connect, discovery, info, join, sign_in, start};
use crate::sign_in::{Authenticator, UP, UV};
use crate::verenigingen::{give_role, member, vereniging};

const STEP: &str = "/sign-in/second-factor";

/// A member who signs in through the issuer as `sub`, holds the role `grant` and the passkey that
/// the returned authenticator answers with.
struct Holder {
    sub: String,
    passkey: Authenticator,
}

/// Vereniging A with the fake issuer connected, and its penningmeester.
async fn connected(app: &Application) -> laravel::Result<(VerenigingId, User)> {
    let (a, pen) = vereniging(app, "A").await?;
    connect(app, a, &pen).await;

    Ok((a, pen))
}

/// Signs member `sub` of vereniging A in through the issuer, adds a passkey after signing in again
/// there (#475), and gives the member the role of `grant`.
async fn holder(
    app: &Application,
    idp: &Idp,
    (a, pen): &(VerenigingId, User),
    sub: &str,
    grant: Option<Grant>,
) -> laravel::Result<Holder> {
    let email = format!("{sub}@example.test");
    let session = join(app, idp, *a, sub, &email).await;

    let start = app.post("/account/passkeys/issuer").with_cookies_from(&session).await;
    let request = authorization(&start);
    idp.answer(idp.sign(&claims(sub, &request["nonce"])), info(sub, &email));
    let back = callback(app, &start, &format!("code=c8&state={}", request["state"])).await;
    let page = app.get("/account/passkeys").with_cookies_from(&back).await;
    let add = page
        .assert_inertia()
        .prop("add")
        .cloned()
        .expect("the creation challenge");
    let mut passkey = Authenticator::new();
    let body = json!({ "credential": passkey.create(&add, UP | UV), "name": "Telefoon" });
    app.post("/account/passkeys")
        .with_cookies_from(&page)
        .json(body)
        .await
        .assert_redirect();

    if let Some(grant) = grant {
        a.scope(async || {
            let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
            give_role(pen, user.id, grant).await.map(drop)
        })
        .await?;
    }

    Ok(Holder {
        sub: sub.to_owned(),
        passkey,
    })
}

/// Signs `holder` in through the issuer with `amr` `["pwd"]`.
async fn one_factor(app: &Application, idp: &Idp, holder: &Holder) -> TestResponse {
    sign_in(app, idp, &holder.sub, &format!("{}@example.test", holder.sub)).await
}

/// Answers the second-factor prompt with `passkey`.
async fn second_factor(app: &Application, session: &TestResponse, passkey: &mut Authenticator) -> TestResponse {
    let page = app.get(STEP).with_cookies_from(session).await;
    let options = page
        .assert_inertia()
        .component("Auth/Passkey")
        .prop("options")
        .cloned()
        .expect("options");
    passkey.counter += 1;
    app.post(STEP)
        .with_cookies_from(&page)
        .json(passkey.get(&options, UP | UV))
        .await
}

async fn audited(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<bool> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .exists()
                .await
        })
        .await
}

/// The parameterless pages a session reaches with a `200`.
async fn reached(app: &Application, session: &TestResponse) -> BTreeSet<String> {
    let listed = app.command("route:list --json").await;
    let routes: Value = serde_json::from_str(listed.output()).expect("route:list prints JSON");
    let mut reached = BTreeSet::new();
    for route in routes.as_array().expect("a list of routes") {
        let uri = route["uri"].as_str().unwrap_or_default();
        let get = route.to_string().contains("\"GET");
        if !get || uri.contains('{') || uri.starts_with("/admin") || uri == "/sign-in/issuer/callback" {
            continue;
        }
        let response = app.get(uri).with_cookies_from(session).await;
        if response.status() == 200 {
            reached.insert(uri.to_owned());
        }
    }
    reached
}

/// The pages a one-factor session may reach: the public site and the member's own pages.
fn open_pages() -> BTreeSet<String> {
    [
        // The public site, the same for everyone.
        "/",
        "/.well-known/oauth-authorization-server",
        "/.well-known/oauth-protected-resource",
        "/.well-known/oauth-protected-resource/mcp",
        "/.well-known/security.txt",
        "/api/oauth/recommand/client.json",
        "/api/version",
        "/contact",
        "/functies",
        "/over",
        "/prijzen",
        "/robots.txt",
        "/sitemap.xml",
        "/veiligheid",
        // The member's own pages.
        "/account/apps",
        "/account/herstelcodes",
        "/account/passkeys",
        "/account/profiel",
        "/account/sessies",
        "/account/weergave",
        "/declaraties",
        "/home",
        // ARCHITECTURE 4.15: a one-factor member may connect a client, which reaches no further than `declaraties`.
        "/oauth/authorize",
        "/recovery-codes",
        "/sessions",
        STEP,
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

// NOTE: ASVS 5.0 6.8.4 and ARCHITECTURE 4.4: Congressus's `amr` `["pwd"]` proves one factor, so a role
// holder gives a passkey before the role counts.
#[laravel::test]
async fn a_role_holder_gives_a_passkey_after_a_one_factor_sign_in(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let a = connected(&app).await?;
    let mut holder = holder(&app, &idp, &a, "7", Some(Grant::Bestuur)).await?;

    let session = one_factor(&app, &idp, &holder).await;
    session.assert_redirect_to(STEP);
    // A role page sends the one-factor session back to the step instead of opening.
    app.get("/boekingen")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to(STEP);

    let passed = second_factor(&app, &session, &mut holder.passkey).await;
    passed.assert_redirect_to("/home");
    app.get("/boekingen").with_cookies_from(&passed).await.assert_ok();
    assert!(audited(a.0, AuditAction::SecondFactorPassed).await?);
    // ASVS 5.0 7.2.4: the session token changed.
    app.get("/boekingen")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/sign-in");

    Ok(())
}

// NOTE: ASVS 5.0 6.3.5: a failed second factor tells the user; the job carries ids only.
#[laravel::test]
async fn a_refused_second_factor_keeps_one_factor_and_tells_the_user(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let a = connected(&app).await?;
    let holder = holder(
        &app,
        &idp,
        &a,
        "7",
        Some(Grant::Kascommissie {
            appointed_on: date(2026, 10, 1),
        }),
    )
    .await?;
    let queue = queue::fake();
    let session = one_factor(&app, &idp, &holder).await;

    // A passkey the user does not hold.
    let mut stranger = Authenticator::new();
    let refused = second_factor(&app, &session, &mut stranger).await;

    refused.assert_redirect_to(STEP);
    let page = app.get(STEP).with_cookies_from(&refused).await;
    assert_eq!(page.assert_inertia().page().flash["secondFactor"], "refused");
    app.get("/boekingen")
        .with_cookies_from(&refused)
        .await
        .assert_redirect_to(STEP);
    assert!(audited(a.0, AuditAction::SecondFactorFailed).await?);
    assert!(!audited(a.0, AuditAction::SecondFactorPassed).await?);
    let pushed = queue.pushed::<FailedSecondFactorNotice>();
    assert_eq!(pushed.len(), 1);
    let job = pushed[0].job();
    assert!(!format!("{job:?}").contains("@example.test"));

    let mail = mail::fake();
    app.job(FailedSecondFactorNotice { ..*job }).await.assert_succeeded();
    let time = job.at.in_tz("Europe/Amsterdam")?.strftime("%Y-%m-%d %H:%M").to_string();
    mail.assert_sent_where::<FailedSecondFactorMail>(|sent| {
        sent.has_to("7@example.test") && sent.text().unwrap_or_default().contains(&time)
    });

    // A body that is no answer is refused before any check.
    app.post(STEP)
        .with_cookies_from(&page)
        .json(json!({ "id": "x" }))
        .await
        .assert_status(422);
    queue.assert_pushed_times::<FailedSecondFactorNotice>(1);

    Ok(())
}

#[laravel::test]
async fn only_a_one_factor_role_holder_with_a_passkey_is_asked(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();

    // A member without a role signs in with one factor and goes home.
    let a = connected(&app).await?;
    let member = holder(&app, &idp, &a, "7", None).await?;
    let session = one_factor(&app, &idp, &member).await;
    session.assert_redirect_to("/home");
    app.get(STEP)
        .with_cookies_from(&session)
        .await
        .assert_redirect_to("/home");
    let passkey = member.passkey;
    app.post(STEP)
        .with_cookies_from(&session)
        .json(passkey.get(
            &json!({ "publicKey": { "challenge": "AAAA", "rpId": "localhost" } }),
            UP | UV,
        ))
        .await
        .assert_status(422);
    assert!(!audited(a.0, AuditAction::SecondFactorPassed).await?);

    // RFC 8176: an `amr` of `mfa` needs no passkey.
    let start = start(&app, "7@example.test").await;
    let request = authorization(&start);
    let mut strong = claims("7", &request["nonce"]);
    strong["amr"] = json!(["pwd", "mfa"]);
    idp.answer(idp.sign(&strong), info("7", "7@example.test"));
    callback(&app, &start, &format!("code=c2&state={}", request["state"]))
        .await
        .assert_redirect_to("/home");

    Ok(())
}

// NOTE: ARCHITECTURE 4.4 ("Leden met één factor"): one factor submits and reads only the own
// declaraties; every page with another person's data or posting lines refuses it.
#[laravel::test]
async fn a_one_factor_session_reaches_no_page_of_its_role(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let a = connected(&app).await?;
    let open = open_pages();

    for (sub, grant) in [
        ("71", Grant::Bestuur),
        (
            "72",
            Grant::Kascommissie {
                appointed_on: date(2026, 10, 1),
            },
        ),
        ("73", Grant::AspirantPenningmeester),
    ] {
        let mut holder = holder(&app, &idp, &a, sub, Some(grant)).await?;
        let session = one_factor(&app, &idp, &holder).await;
        session.assert_redirect_to(STEP);
        let reached = reached(&app, &session).await;
        // The sweep reads the routes: a one-factor session reaches its own pages.
        assert!(
            reached.contains("/home") && reached.contains("/declaraties"),
            "{reached:?}"
        );
        assert!(
            reached.is_subset(&open),
            "{grant:?}: {:?}",
            reached.difference(&open).collect::<Vec<_>>()
        );

        let passed = second_factor(&app, &session, &mut holder.passkey).await;
        passed.assert_redirect_to("/home");
        app.get("/boekingen").with_cookies_from(&passed).await.assert_ok();
    }

    Ok(())
}

// NOTE: ASVS 5.0 6.8.4 and ARCHITECTURE 4.4: the penningmeester, too, reaches only the own pages
// with one factor, until the passkey answers.
#[laravel::test]
async fn a_one_factor_penningmeester_session_reaches_no_page_of_its_role(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let (_, _, session, mut passkey) = founder(&app, "A").await?;
    linked(&app, &idp, &session, &mut passkey, "9101").await;

    let one = sign_in(&app, &idp, "9101", "pen@example.test").await;
    one.assert_redirect_to(STEP);
    let reached = reached(&app, &one).await;
    let open = open_pages();
    assert!(
        reached.contains("/home") && reached.is_subset(&open),
        "{:?}",
        reached.difference(&open).collect::<Vec<_>>()
    );

    let passed = second_factor(&app, &one, &mut passkey).await;
    passed.assert_redirect_to("/home");
    app.get("/boekingen").with_cookies_from(&passed).await.assert_ok();

    Ok(())
}

// NOTE: owner, 2026-12-15 (ARCHITECTURE 4.4): TOTP is never the second factor of a full-ledger role,
// so OpenCash has no TOTP enrolment at all.
#[laravel::test]
async fn no_route_enrols_an_authenticator_app(app: Application) {
    let listed = app.command("route:list --json").await;
    let output = listed.output().to_ascii_lowercase();
    for word in ["totp", "two-factor", "authenticator-app", "otp"] {
        assert!(!output.contains(word), "{word}");
    }
}

/// Joins member `sub` of vereniging A through an invitation and the issuer, gives the member the
/// role of `grant`, without a passkey, and signs in again.
async fn without_passkey(
    app: &Application,
    idp: &Idp,
    (a, pen): &(VerenigingId, User),
    sub: &str,
    grant: Option<Grant>,
) -> laravel::Result<TestResponse> {
    let email = format!("{sub}@example.test");
    join(app, idp, *a, sub, &email).await;
    if let Some(grant) = grant {
        a.scope(async || {
            let user = User::query().order_by(User::id.desc()).first_or_fail().await?;
            give_role(pen, user.id, grant).await.map(drop)
        })
        .await?;
    }

    Ok(sign_in(app, idp, sub, &email).await)
}

/// Whether the passkeys page tells the session that the role needs a passkey.
async fn told_to_add(app: &Application, session: &TestResponse) -> bool {
    let page = app.get("/account/passkeys").with_cookies_from(session).await;
    page.assert_inertia().prop("roleNeedsPasskey") == Some(&json!(true))
}

// NOTE: owner, 2026-12-18 (#57): a one-factor role holder keeps the member pages and is sent to add a
// passkey, or to give the one held, at the first page of the role; a member is refused as before.
#[laravel::test]
async fn a_role_page_sends_a_one_factor_role_holder_to_the_passkey(app: Application) -> laravel::Result<()> {
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let a = connected(&app).await?;

    let bestuur = without_passkey(&app, &idp, &a, "81", Some(Grant::Bestuur)).await?;
    app.get("/boekingen")
        .with_cookies_from(&bestuur)
        .await
        .assert_redirect_to("/account/passkeys");
    assert!(told_to_add(&app, &bestuur).await);
    app.get("/declaraties").with_cookies_from(&bestuur).await.assert_ok();

    let lid = without_passkey(&app, &idp, &a, "82", None).await?;
    app.get("/boekingen").with_cookies_from(&lid).await.assert_forbidden();
    assert!(!told_to_add(&app, &lid).await);

    let holder = holder(&app, &idp, &a, "83", Some(Grant::Bestuur)).await?;
    let session = one_factor(&app, &idp, &holder).await;
    app.get("/boekingen")
        .with_cookies_from(&session)
        .await
        .assert_redirect_to(STEP);
    assert!(!told_to_add(&app, &session).await);

    Ok(())
}

// NOTE: ARCHITECTURE 4.4 ("Leden met één factor"): the pages that show one entry, document, account,
// declaratie or boekjaar refuse a one-factor session as the overviews do.
#[laravel::test]
async fn a_one_factor_session_reaches_no_page_with_an_id_of_its_role(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let idp = Idp::new();
    let _http = idp.fake(discovery());
    let _queue = queue::fake();
    let (va, pen) = connected(&app).await?;
    let lid = va.scope(async || member("Ander Lid").await).await?;
    submit(&app, va, &lid, 1250, 7).await.assert_redirect();
    let declaratie = last(va).await?;
    let cost = account(va, "4010").await?;
    post(
        &app,
        va,
        &pen,
        &format!("/declaraties/{}/goedkeuring", declaratie.id),
        json!({ "account": cost, "kind": "aankoop", "kostenplaats": super::declaraties::algemeen(va).await? }),
    )
    .await
    .assert_redirect();
    check_now().await?;
    let approved = last(va).await?;
    let entry = approved.journal_entry_id.expect("an entry");
    let document = approved.document_id.expect("a receipt");
    let boekjaar = va.scope(async || Boekjaar::query().first_or_fail().await).await?.id;
    let pages = [
        format!("/boekingen/{entry}"),
        format!("/boekingen/{entry}/correctie"),
        format!("/documenten/{document}/bestand"),
        format!("/documenten/{document}/pagina/1"),
        format!("/declaraties/{}", declaratie.id),
        format!("/declaraties/{}/bon/1", declaratie.id),
        format!("/rapporten/grootboek/{cost}"),
        format!("/exports/{boekjaar}"),
    ];
    let a = (va, pen);

    for (sub, grant) in [
        ("91", Grant::Bestuur),
        (
            "92",
            Grant::Kascommissie {
                appointed_on: date(2026, 10, 1),
            },
        ),
        ("93", Grant::AspirantPenningmeester),
    ] {
        let mut holder = holder(&app, &idp, &a, sub, Some(grant)).await?;
        let session = one_factor(&app, &idp, &holder).await;
        for (case, page) in pages.iter().enumerate() {
            let response = app.get(page).with_cookies_from(&session).await;
            assert!(
                !response.status().is_success(),
                "{grant:?} page {case}: {}",
                response.status()
            );
        }

        // The same pages open once the second factor passed, so the ids above are real.
        let passed = second_factor(&app, &session, &mut holder.passkey).await;
        passed.assert_redirect_to("/home");
        app.get(&pages[0]).with_cookies_from(&passed).await.assert_ok();
    }

    Ok(())
}
