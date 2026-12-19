// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Connecting a vereniging's Mollie account through Mollie Connect, against a Mollie the HTTP fake
//! plays with synthetic answers shaped as the Mollie OpenAPI document's examples: the authorization
//! request, the code exchange, the stored tokens, the roles and verenigingen that may not, and the
//! revocation on disconnect.

use std::collections::HashMap;

use app::config::services::OpenBao;
use app::models::{AuditAction, AuditRecord, MollieConnection, Vereniging, VerenigingId, VerenigingStatus};
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const CLIENT_ID: &str = "app_SyntheticClient01";
const CLIENT_SECRET: &str = "synthetic-client-secret";
const REFRESH: &str = "refresh_SyntheticRefreshToken01";
const ACCESS: &str = "access_SyntheticAccessToken01";
const SETTINGS: &str = "/settings/koppelingen/mollie";
const MOLLIE: &str = "/integrations/mollie";
/// Every scope OpenCash asks, as Mollie lists the granted ones.
pub(crate) const GRANTED: &str = "payments.read refunds.read settlements.read balances.read balance-reports.read invoices.read organizations.read profiles.read payment-links.read webhooks.read webhooks.write";

pub(crate) fn with_mollie() -> Application {
    app::testing::configure()
        .with_env("MOLLIE_CLIENT_ID", CLIENT_ID)
        .with_env("MOLLIE_CLIENT_SECRET", CLIENT_SECRET)
        .create()
}

fn without_mollie() -> Application {
    app::testing::configure()
        .with_env("MOLLIE_CLIENT_ID", "")
        .with_env("MOLLIE_CLIENT_SECRET", "")
        .create()
}

/// Fakes Mollie with `tokens` at its token endpoint; the key service runs for real.
pub(crate) fn mollie(tokens: impl Into<client::FakeHandler>) -> client::HttpFake {
    let openbao = laravel::config()
        .section::<OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with("api.mollie.com/oauth2/tokens", tokens)
        .with(
            "api.mollie.com/v2/organizations/me*",
            json!({ "resource": "organization", "id": "org_12345678", "name": "Synthetische Studievereniging" }),
        )
}

pub(crate) fn tokens(scope: &str) -> Value {
    json!({
        "access_token": ACCESS,
        "refresh_token": REFRESH,
        "expires_in": 3600,
        "token_type": "bearer",
        "scope": scope,
    })
}

/// The query of the authorization request a response sends the browser to.
fn authorization(response: &TestResponse) -> HashMap<String, String> {
    let location = response.header("location").expect("a redirect to Mollie");
    assert!(
        location.starts_with("https://my.mollie.com/oauth2/authorize?"),
        "{location}"
    );
    url::Url::parse(location)
        .expect("a URL")
        .query_pairs()
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect()
}

async fn callback(
    app: &Application,
    start: &TestResponse,
    vereniging: VerenigingId,
    pen: &app::models::User,
    query: &str,
) -> TestResponse {
    as_user(
        app.get(format!("{MOLLIE}/callback?{query}")).with_cookies_from(start),
        vereniging,
        pen,
    )
    .await
}

/// Connects Mollie for `pen` and returns the callback's response.
pub(crate) async fn connect(app: &Application, vereniging: VerenigingId, pen: &app::models::User) -> TestResponse {
    let start = as_user(app.post(MOLLIE), vereniging, pen).await;
    let state = authorization(&start)["state"].clone();
    callback(
        app,
        &start,
        vereniging,
        pen,
        &format!("code=auth_Synthetic01&state={state}"),
    )
    .await
}

async fn outcome(app: &Application, back: &TestResponse, vereniging: VerenigingId, pen: &app::models::User) -> Value {
    back.assert_redirect_to(SETTINGS);
    let page = as_user(app.get(SETTINGS).with_cookies_from(back), vereniging, pen).await;
    page.assert_inertia().page().flash["mollie"].clone()
}

async fn connection(vereniging: VerenigingId) -> laravel::Result<Option<MollieConnection>> {
    vereniging.scope(async || MollieConnection::of(vereniging).await).await
}

async fn set_status(vereniging: VerenigingId, status: VerenigingStatus) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            let mut row = Vereniging::find_or_fail(vereniging).await?;
            update!(row { status }).await.map(drop)
        })
        .await
}

async fn actions(vereniging: VerenigingId, action: AuditAction) -> laravel::Result<u64> {
    vereniging
        .scope(async || {
            AuditRecord::query()
                .filter(AuditRecord::action.eq(action))
                .count()
                .await
        })
        .await
}

// NOTE: Mollie docs "Onboard merchants" steps 2 and 3, and "Generate tokens": the authorization
// request, then the code exchanged with the client credentials by Basic authentication.
#[laravel::test(app = with_mollie)]
async fn the_penningmeester_connects_mollie_and_the_token_stays_encrypted(app: Application) -> laravel::Result<()> {
    let http = mollie(tokens(GRANTED));
    let (a, pen) = vereniging(&app, "A").await?;

    let start = as_user(app.post(MOLLIE), a, &pen).await;
    let request = authorization(&start);
    assert_eq!(request["client_id"], CLIENT_ID);
    assert_eq!(request["response_type"], "code");
    assert_eq!(request["scope"], GRANTED);
    // NOTE: #61: the balance report reconciles the Mollie-saldo, the profile and the payment link
    // key a payment; asked before any vereniging connects, since an added scope needs a new grant.
    for scope in ["balance-reports.read", "profiles.read", "payment-links.read"] {
        assert!(request["scope"].split(' ').any(|asked| asked == scope), "{scope}");
    }
    assert!(request["redirect_uri"].ends_with("/integrations/mollie/callback"));
    assert!(request["state"].len() >= 32);

    let back = callback(
        &app,
        &start,
        a,
        &pen,
        &format!("code=auth_Synthetic01&state={}", request["state"]),
    )
    .await;
    assert_eq!(outcome(&app, &back, a, &pen).await, "connected");

    http.assert_sent(|request: &Request| {
        request.method() == Method::POST
            && request.url() == "https://api.mollie.com/oauth2/tokens"
            && request
                .header("authorization")
                .is_some_and(|value| value.starts_with("Basic "))
            && request.data()["grant_type"] == "authorization_code"
            && request.data()["code"] == "auth_Synthetic01"
    });
    // get-current-organization defines no `testmode` (Mollie OpenAPI), so even off production the
    // request carries none.
    http.assert_sent(|request: &Request| {
        request.url().starts_with("https://api.mollie.com/v2/organizations/me")
            && request.has_header("authorization", &format!("Bearer {ACCESS}"))
    });
    assert!(
        http.sent()
            .iter()
            .filter(|request| request.url().contains("/v2/organizations/me"))
            .all(|request| !request.url().contains("testmode"))
    );
    let stored = connection(a).await?.expect("a connection");
    assert!(
        !stored
            .refresh_token
            .windows(REFRESH.len())
            .any(|part| part == REFRESH.as_bytes())
    );
    assert_eq!(a.scope(async || stored.decrypt_refresh_token().await).await?, REFRESH);
    assert_eq!(stored.connected_by, pen.id);
    assert_eq!(actions(a, AuditAction::MollieConnected).await?, 1);

    let page = as_user(app.get(SETTINGS), a, &pen).await;
    let mollie = page.assert_inertia().prop("details").cloned().expect("the connection");
    assert_eq!(mollie["organization"], "Synthetische Studievereniging");
    assert!(
        !page.text().contains(REFRESH) && !page.text().contains(ACCESS),
        "no token reaches the page"
    );

    Ok(())
}

// NOTE: RFC 6749 section 10.12: an answer whose `state` this session did not send is refused, and a
// pending state is used once.
#[laravel::test(app = with_mollie)]
async fn an_answer_without_this_sessions_state_connects_nothing(app: Application) -> laravel::Result<()> {
    let http = mollie(tokens(GRANTED));
    let (a, pen) = vereniging(&app, "A").await?;
    let start = as_user(app.post(MOLLIE), a, &pen).await;
    let state = authorization(&start)["state"].clone();

    let forged = callback(&app, &start, a, &pen, "code=auth_Synthetic01&state=forged").await;
    assert_eq!(outcome(&app, &forged, a, &pen).await, "invalid");
    // The forged answer used up the pending state, so the real one is refused too.
    let late = callback(&app, &start, a, &pen, &format!("code=auth_Synthetic01&state={state}")).await;
    assert_eq!(outcome(&app, &late, a, &pen).await, "invalid");
    let unstarted = as_user(
        app.get(format!("{MOLLIE}/callback?code=auth_Synthetic01&state={state}")),
        a,
        &pen,
    )
    .await;
    assert_eq!(outcome(&app, &unstarted, a, &pen).await, "invalid");

    http.assert_not_sent(|request: &Request| request.url().contains("oauth2/tokens"));
    assert!(connection(a).await?.is_none());

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn a_declined_or_narrowed_authorization_connects_nothing(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = mollie(tokens(GRANTED));
        let start = as_user(app.post(MOLLIE), a, &pen).await;
        let state = authorization(&start)["state"].clone();
        let back = callback(&app, &start, a, &pen, &format!("error=access_denied&state={state}")).await;
        assert_eq!(outcome(&app, &back, a, &pen).await, "denied");
    }
    {
        let _http = mollie(tokens("payments.read organizations.read"));
        assert_eq!(outcome(&app, &connect(&app, a, &pen).await, a, &pen).await, "scopes");
    }
    {
        let _http = mollie(
            client::response()
                .status(401)
                .json(json!({ "status": 401, "title": "Unauthorized Request", "detail": "Missing authentication, or failed to authenticate" })),
        );
        assert_eq!(outcome(&app, &connect(&app, a, &pen).await, a, &pen).await, "refused");
    }
    {
        let _http = mollie(client::failed_connection());
        assert_eq!(
            outcome(&app, &connect(&app, a, &pen).await, a, &pen).await,
            "unreachable"
        );
    }
    assert!(connection(a).await?.is_none());
    assert_eq!(actions(a, AuditAction::MollieConnected).await?, 0);

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn only_the_penningmeester_connects_or_disconnects_mollie(app: Application) -> laravel::Result<()> {
    let http = mollie(tokens(GRANTED));
    let cast = Cast::new(&app, "A").await?;

    for actor in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(MOLLIE), cast.id, actor).await.assert_forbidden();
        as_user(app.delete(MOLLIE), cast.id, actor).await.assert_forbidden();
        let start = as_user(app.post(MOLLIE), cast.id, &cast.pen).await;
        let state = authorization(&start)["state"].clone();
        as_user(
            app.get(format!("{MOLLIE}/callback?code=auth_Synthetic01&state={state}"))
                .with_cookies_from(&start),
            cast.id,
            actor,
        )
        .await
        .assert_forbidden();
    }
    for reader in [&cast.kascommissie, &cast.lid] {
        as_user(app.get(SETTINGS), cast.id, reader).await.assert_forbidden();
    }
    let page = as_user(app.get(SETTINGS), cast.id, &cast.bestuurslid).await;
    assert_eq!(page.assert_inertia().prop("canEdit"), Some(&json!(false)));
    assert!(connection(cast.id).await?.is_none());
    http.assert_not_sent(|request: &Request| request.url().contains("oauth2/tokens"));

    Ok(())
}

// NOTE: docs/ARCHITECTURE.md 4.3 and ASVS 5.0 8.3.1: a vereniging the OpenCash team has not
// approved reaches no third party, enforced by the policy.
#[laravel::test(app = with_mollie)]
async fn a_vereniging_that_is_not_approved_cannot_connect_mollie(app: Application) -> laravel::Result<()> {
    let http = mollie(tokens(GRANTED));
    let (a, pen) = vereniging(&app, "A").await?;

    for status in [
        VerenigingStatus::Pending,
        VerenigingStatus::Rejected,
        VerenigingStatus::Suspended,
    ] {
        set_status(a, status).await?;
        as_user(app.post(MOLLIE), a, &pen).await.assert_forbidden();
    }
    set_status(a, VerenigingStatus::Active).await?;
    let start = as_user(app.post(MOLLIE), a, &pen).await;
    let state = authorization(&start)["state"].clone();
    set_status(a, VerenigingStatus::Pending).await?;
    callback(&app, &start, a, &pen, &format!("code=auth_Synthetic01&state={state}"))
        .await
        .assert_forbidden();

    assert!(connection(a).await?.is_none());
    http.assert_not_sent(|request: &Request| request.url().contains("organizations/me"));

    Ok(())
}

#[laravel::test(app = with_mollie)]
async fn another_vereniging_never_sees_or_ends_the_connection(app: Application) -> laravel::Result<()> {
    let http = mollie(tokens(GRANTED));
    let (a, pen_a) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    connect(&app, a, &pen_a).await;

    let page = as_user(app.get(SETTINGS), b, &pen_b).await;
    assert_eq!(page.assert_inertia().prop("details"), Some(&Value::Null));
    as_user(app.delete(MOLLIE), b, &pen_b).await.assert_not_found();

    assert!(connection(a).await?.is_some());
    http.assert_not_sent(|request: &Request| request.method() == Method::DELETE);

    Ok(())
}

// NOTE: Mollie docs "Revoke tokens": OpenCash revokes the refresh token before it forgets it.
#[laravel::test(app = with_mollie)]
async fn disconnecting_revokes_the_token_at_mollie(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = mollie(tokens(GRANTED));
        connect(&app, a, &pen).await;
    }

    // An outage keeps the connection, so a retry revokes it.
    {
        let _http = mollie(client::failed_connection());
        let back = as_user(app.delete(MOLLIE), a, &pen).await;
        assert_eq!(outcome(&app, &back, a, &pen).await, "unreachable");
        assert!(connection(a).await?.is_some());
    }

    let http = mollie(204);
    as_user(app.delete(MOLLIE), a, &pen).await.assert_redirect_to(SETTINGS);
    http.assert_sent(|request: &Request| {
        request.method() == Method::DELETE
            && request.url() == "https://api.mollie.com/oauth2/tokens"
            && request.data()["token_type_hint"] == "refresh_token"
            && request.data()["token"] == REFRESH
    });
    assert!(connection(a).await?.is_none());
    assert_eq!(actions(a, AuditAction::MollieDisconnected).await?, 1);

    Ok(())
}

// A merchant may revoke OpenCash in the Mollie dashboard first; the connection ends all the same.
#[laravel::test(app = with_mollie)]
async fn a_token_the_merchant_revoked_already_still_disconnects(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    {
        let _http = mollie(tokens(GRANTED));
        connect(&app, a, &pen).await;
    }
    let _http = mollie(
        client::response()
            .status(401)
            .json(json!({ "status": 401, "title": "Unauthorized Request" })),
    );

    as_user(app.delete(MOLLIE), a, &pen).await.assert_redirect_to(SETTINGS);
    assert!(connection(a).await?.is_none());

    Ok(())
}

#[laravel::test(app = without_mollie)]
async fn a_server_without_a_mollie_app_offers_no_connection(app: Application) -> laravel::Result<()> {
    let http = mollie(tokens(GRANTED));
    let (a, pen) = vereniging(&app, "A").await?;

    let page = as_user(app.get(SETTINGS), a, &pen).await;
    assert_eq!(
        page.assert_inertia()
            .prop("integration")
            .map(|integration| &integration["available"]),
        Some(&json!(false))
    );
    as_user(app.post(MOLLIE), a, &pen).await.assert_status(503);
    http.assert_not_sent(|request: &Request| request.url().contains("mollie.com"));

    Ok(())
}

// NOTE: OWASP ASVS 5.0 15.2.2: an answer of Mollie is read within a size cap, so one past it is
// refused before it takes the memory of the server.
#[laravel::test]
async fn an_answer_of_mollie_past_the_size_cap_is_refused(_app: Application) -> laravel::Result<()> {
    let access = app::mollie::Access::connected("access_synthetic".to_owned());
    let padding = " ".repeat(9 * 1024 * 1024);
    {
        let _http = client::fake().with(
            "api.mollie.com/v2/organizations/me*",
            client::response().body(format!(r#"{{"id":"org_1","name":"Synthetica"}}{padding}"#)),
        );
        assert!(matches!(
            app::mollie::organization(&access).await,
            Err(app::mollie::MollieError::Unreadable("size"))
        ));
    }
    let _http = client::fake().with(
        "api.mollie.com/v2/organizations/me*",
        client::response().body(r#"{"id":"org_1","name":"Synthetica"}"#),
    );
    assert_eq!(
        app::mollie::organization(&access)
            .await
            .map(|org| org.id)
            .ok()
            .as_deref(),
        Some("org_1")
    );

    Ok(())
}
