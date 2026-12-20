// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The end of the bank's consent for Ponto: the banner from 14 days before, the one mail 7 days
//! before, and the renewal at Ponto, against a Ponto the HTTP fake plays with synthetic answers.

use app::mail::{PontoConsentMail, PontoConsentNotice};
use app::models::{PontoAccount, PontoConnection, PontoRead, ReadOutcome, User, VerenigingId};
use jiff::SignedDuration;
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::mail;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::bank_import::{iban, register};
use crate::ponto::{
    ACCOUNT, API, ORGANIZATION, OTHER_ORGANIZATION, PONTO, SETTINGS, account, accounts, connect, idempotency_key,
    ponto, ponto_after, tokens, with_ponto,
};
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const SCOPES: &str = "ai name offline_access";
const REDIRECT: &str =
    "https://authorize.ponto.example.test/reauthorization-requests/00000000-0000-4000-8000-0000000a7401";

/// The account on IBAN 1 whose consent ends `days` days from now.
fn ending_in(id: &str, days: i64) -> Value {
    let ends = laravel::now()
        .checked_add(SignedDuration::from_hours(days * 24))
        .expect("a time");
    let mut listed = account(id, &iban(1));
    listed["attributes"]["authorizationExpirationExpectedAt"] = json!(ends.to_string());
    listed
}

/// Links `vereniging` to `organization` with its account on IBAN 1 ending in `days` days.
async fn linked(app: &Application, vereniging: VerenigingId, pen: &User, organization: &str, days: i64) {
    register(app, vereniging, pen, 1).await.assert_redirect();
    let id = if organization == ORGANIZATION {
        ACCOUNT
    } else {
        "00000000-0000-4000-8000-0000000acc0b"
    };
    let _http = ponto(tokens(SCOPES), organization, vec![ending_in(id, days)]);
    connect(app, vereniging, pen).await;
}

async fn banner(app: &Application, path: &str, vereniging: VerenigingId, user: &User) -> Value {
    as_user(app.get(path), vereniging, user)
        .await
        .assert_inertia()
        .prop("pontoConsent")
        .cloned()
        .unwrap_or(Value::Null)
}

// NOTE: decision of 2026-12-19 on #181: from 14 days before the consent ends, Home,
// Bankrekeningen and the Ponto page show the banner to whoever may renew it.
#[laravel::test(app = with_ponto)]
async fn a_consent_ending_within_two_weeks_shows_the_banner_to_the_penningmeester(
    app: Application,
) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    linked(&app, cast.id, &cast.pen, ORGANIZATION, 10).await;
    let (b, pen_b) = vereniging(&app, "B").await?;
    linked(&app, b, &pen_b, OTHER_ORGANIZATION, 20).await;
    let id = accounts(cast.id).await?[0].id;

    for path in ["/home", "/settings/bankrekeningen"] {
        let shown = banner(&app, path, cast.id, &cast.pen).await;
        assert_eq!(shown["account"], id, "{path}");
        assert_eq!(shown["lapsed"], false, "{path}");
        assert!(shown["endsAt"].is_string(), "{path}");
        assert_eq!(
            banner(&app, path, cast.id, &cast.bestuurslid).await,
            Value::Null,
            "{path}"
        );
        assert_eq!(banner(&app, path, b, &pen_b).await, Value::Null, "{path}");
    }

    // The Ponto page of Koppelingen shows the same consent and asks for attention.
    let page = |vereniging, user| as_user(app.get(SETTINGS), vereniging, user);
    let shown = page(cast.id, &cast.pen).await.assert_inertia();
    assert_eq!(shown.prop("details").expect("details")["consent"]["account"], id);
    assert_eq!(shown.prop("integration").expect("integration")["status"], "attention");
    let theirs = page(b, &pen_b).await.assert_inertia();
    assert_eq!(theirs.prop("details").expect("details")["consent"], Value::Null);
    assert_eq!(theirs.prop("integration").expect("integration")["status"], "connected");

    Ok(())
}

#[laravel::test(app = with_ponto)]
async fn an_ended_or_refused_consent_says_reading_stopped(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    linked(&app, a, &pen, ORGANIZATION, -1).await;
    let shown = banner(&app, "/home", a, &pen).await;
    assert_eq!(shown["lapsed"], true);
    assert!(shown["account"].is_number());

    {
        let _http = ponto(
            client::response().status(400).json(json!({ "error": "invalid_grant" })),
            ORGANIZATION,
            vec![],
        );
        assert!(PontoConnection::read(a, None).await.is_err());
    }
    let shown = banner(&app, "/home", a, &pen).await;
    assert_eq!(shown["endsAt"], Value::Null);
    assert_eq!(shown["account"], Value::Null);
    assert_eq!(shown["lapsed"], true);
    assert_eq!(shown["stopped"], Value::Null);
    assert_eq!(outcome(a).await?, Some(ReadOutcome::RefusedToken));

    Ok(())
}

// NOTE: decision of 2026-12-19 on #181: one mail to the penningmeester 7 days before, no further
// mails.
#[laravel::test(app = with_ponto)]
async fn the_penningmeester_gets_one_mail_a_week_before_the_consent_ends(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    linked(&app, cast.id, &cast.pen, ORGANIZATION, 5).await;
    let (b, pen_b) = vereniging(&app, "B").await?;
    linked(&app, b, &pen_b, OTHER_ORGANIZATION, 10).await;
    let mail = mail::fake();

    for _ in 0..2 {
        app.job(PontoConsentNotice { vereniging: cast.id })
            .await
            .assert_succeeded();
        app.job(PontoConsentNotice { vereniging: b }).await.assert_succeeded();
    }

    let email = cast.id.scope(async || cast.pen.person().await).await?.email;
    mail.assert_sent_times::<PontoConsentMail>(1);
    mail.assert_sent_where::<PontoConsentMail>(|sent| {
        let html = sent.html().unwrap_or_default();
        sent.has_to(&email)
            && sent
                .subject()
                .starts_with("De toestemming van de bank voor Ponto loopt af op")
            && html.contains("Toestemming vernieuwen")
            && ![":date", ":vereniging"].iter().any(|left| html.contains(left))
    });

    Ok(())
}

// NOTE: Ponto Connect v2 services, "Account Reauthorization", and API reference, "Request Account
// Reauthorization".
#[laravel::test(app = with_ponto)]
async fn the_penningmeester_renews_the_consent_at_ponto(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    linked(&app, cast.id, &cast.pen, ORGANIZATION, 10).await;
    let (b, pen_b) = vereniging(&app, "B").await?;
    let id = accounts(cast.id).await?[0].id;
    let renew = format!("{PONTO}/accounts/{id}/reauthorization");
    let fake = client::fake().with(
        &format!("{API}/accounts/*/reauthorization-requests"),
        json!({ "data": {
            "type": "reauthorizationRequest",
            "id": "00000000-0000-4000-8000-0000000a7401",
            "attributes": {},
            "links": { "redirect": REDIRECT },
        } }),
    );
    let http = ponto_after(fake, tokens(SCOPES), ORGANIZATION, vec![ending_in(ACCOUNT, 10)]);
    let queue = queue::fake();

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(&renew), cast.id, actor).await.assert_forbidden();
    }
    as_user(app.post(&renew), b, &pen_b).await.assert_not_found();
    http.assert_not_sent(|request: &Request| request.url().contains("reauthorization-requests"));

    let start = as_user(app.post(&renew), cast.id, &cast.pen).await;
    assert_eq!(start.header("location"), Some(REDIRECT));
    http.assert_sent(|request: &Request| {
        request.method() == Method::POST
            && request.url() == format!("https://{API}/accounts/{ACCOUNT}/reauthorization-requests")
            && request.data()["data"]["type"] == "reauthorizationRequest"
            && request.data()["data"]["attributes"]["redirectUri"]
                .as_str()
                .is_some_and(|uri| uri.ends_with("/integrations/ponto/callback"))
            && idempotency_key(request).is_some()
    });

    let back = as_user(
        app.get(format!("{PONTO}/callback")).with_cookies_from(&start),
        cast.id,
        &cast.pen,
    )
    .await;
    back.assert_redirect_to(SETTINGS);
    let page = as_user(app.get(SETTINGS).with_cookies_from(&back), cast.id, &cast.pen).await;
    assert_eq!(page.assert_inertia().page().flash["ponto"], "reading");
    let pushed = queue.pushed::<PontoRead>();
    assert_eq!(pushed.len(), 1);
    assert!(pushed[0].job().customer_ip.is_some());

    // A second return without a renewal this session started is no renewal.
    let again = as_user(
        app.get(format!("{PONTO}/callback")).with_cookies_from(&back),
        cast.id,
        &cast.pen,
    )
    .await;
    let page = as_user(app.get(SETTINGS).with_cookies_from(&again), cast.id, &cast.pen).await;
    assert_eq!(page.assert_inertia().page().flash["ponto"], "invalid");
    assert_eq!(queue.pushed::<PontoRead>().len(), 1);
    assert!(
        cast.id
            .scope(async || PontoAccount::of(cast.id).await)
            .await?
            .iter()
            .all(|account| account.bank_account_id.is_some())
    );

    Ok(())
}

/// Reads `vereniging` through a Ponto that answers its accounts with `answer`.
async fn read_answered(vereniging: VerenigingId, answer: impl Into<client::FakeHandler>) -> laravel::Result<()> {
    let _http = ponto_after(
        client::fake().with(&format!("{API}/accounts*"), answer),
        tokens(SCOPES),
        ORGANIZATION,
        vec![],
    );
    PontoConnection::read(vereniging, None).await
}

/// Reads `vereniging` through a Ponto that answers as it did at linking.
async fn read_through(vereniging: VerenigingId) -> laravel::Result<()> {
    let _http = ponto(tokens(SCOPES), ORGANIZATION, vec![ending_in(ACCOUNT, 60)]);
    PontoConnection::read(vereniging, None).await
}

async fn outcome(vereniging: VerenigingId) -> laravel::Result<Option<ReadOutcome>> {
    Ok(vereniging
        .scope(async || PontoConnection::of(vereniging).await)
        .await?
        .expect("a connection")
        .read_outcome)
}

// NOTE: decision on #1037: every read records how it ended, and the pages say why reading
// stopped to whoever may act on Ponto, until a read goes through.
#[laravel::test(app = with_ponto)]
async fn every_read_records_how_it_ended_and_the_pages_say_why_reading_stopped(
    app: Application,
) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    linked(&app, cast.id, &cast.pen, ORGANIZATION, 60).await;
    let (b, pen_b) = vereniging(&app, "B").await?;
    linked(&app, b, &pen_b, OTHER_ORGANIZATION, 60).await;
    assert_eq!(outcome(cast.id).await?, Some(ReadOutcome::Read));

    let stops = [
        (client::response().status(503), ReadOutcome::Unreachable, "unreachable"),
        (
            client::response().json(json!({ "data": "no accounts" })),
            ReadOutcome::Unreadable,
            "unreadable",
        ),
        (
            client::response()
                .status(403)
                .json(json!({ "errors": [{ "code": "accountAccessForbidden" }] })),
            ReadOutcome::Refused,
            "refused",
        ),
    ];
    for (answer, recorded, stopped) in stops {
        assert!(read_answered(cast.id, answer).await.is_err());
        assert_eq!(outcome(cast.id).await?, Some(recorded));
        for path in ["/home", "/te-verwerken", "/settings/bankrekeningen"] {
            let shown = banner(&app, path, cast.id, &cast.pen).await;
            assert_eq!(shown["stopped"], stopped, "{path}");
            assert!(shown["readAt"].is_string(), "{path}");
            assert_eq!(shown["lapsed"], false, "{path}");
            for other in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant] {
                assert_eq!(banner(&app, path, cast.id, other).await, Value::Null, "{path}");
            }
            assert_eq!(banner(&app, path, b, &pen_b).await, Value::Null, "{path}");
        }
        // Trying again later is all it takes, so Koppelingen asks the penningmeester for nothing.
        let page = as_user(app.get(SETTINGS), cast.id, &cast.pen).await.assert_inertia();
        assert_eq!(page.prop("details").expect("details")["consent"]["stopped"], stopped);
        assert_eq!(page.prop("integration").expect("integration")["status"], "connected");
    }
    // A member without a role reaches neither Te verwerken nor Bankrekeningen.
    as_user(app.get("/te-verwerken"), cast.id, &cast.lid)
        .await
        .assert_forbidden();
    as_user(app.get("/settings/bankrekeningen"), cast.id, &cast.lid)
        .await
        .assert_forbidden();
    assert_eq!(banner(&app, "/home", cast.id, &cast.lid).await, Value::Null);

    read_through(cast.id).await?;
    assert_eq!(outcome(cast.id).await?, Some(ReadOutcome::Read));
    assert_eq!(banner(&app, "/te-verwerken", cast.id, &cast.pen).await, Value::Null);
    assert_eq!(outcome(b).await?, Some(ReadOutcome::Read));

    Ok(())
}
