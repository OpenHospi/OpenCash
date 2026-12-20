// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Receiving e-invoices over Peppol through the vereniging's own Recommand team, against a
//! Recommand the HTTP fake plays with synthetic answers shaped as the examples of Recommand's
//! "OAuth for apps", "Receiving documents" and "Working with webhooks" guides: the link with PKCE,
//! the fetch of the inbox into Te verwerken, the webhook, and the roles and verenigingen that may not.

use std::collections::HashMap;

use app::models::{
    AuditAction, Document, FetchOutcome, ReceivedOutcome, RecommandConnection, RecommandDocument, RecommandFetch,
    Vereniging, VerenigingId,
};
use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::queue;
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::documents::session;
use crate::e_invoices::invoice;
use crate::ponto::actions;
use crate::roles::{Cast, as_user};
use crate::verenigingen::vereniging;

const RECOMMAND: &str = "/integrations/recommand";
const SETTINGS: &str = "/settings/koppelingen/recommand";
const API: &str = "app.recommand.eu/api";
const AUTHORIZE: &str = "https://app.recommand.eu/oauth/authorize";
const TEAM: &str = "team_synthetic01";
const REFRESH: &str = "ort_SyntheticRecommandRefresh01";
const NEXT_REFRESH: &str = "ort_SyntheticRecommandRefresh02";
const ACCESS: &str = "SyntheticRecommandAccess01";
const SCOPES: &str = "exchange.documents.read exchange.documents.mark_as_read exchange.companies.read \
                      exchange.webhooks.write exchange.webhooks.delete";
const WEBHOOK: &str = "wh_synthetic01";

/// Recommand's token answer, granting `teams` as `(id, scope)`.
fn tokens(refresh: &str, teams: &[(&str, &str)]) -> Value {
    json!({
        "access_token": ACCESS,
        "expires_in": 3600,
        "refresh_token": refresh,
        "scope": SCOPES,
        "teams": teams
            .iter()
            .map(|(id, scope)| json!({ "id": id, "name": "Synthetische Studievereniging", "scope": scope }))
            .collect::<Vec<_>>(),
        "token_type": "Bearer",
    })
}

/// An inbox entry, as the inbox lists a document.
fn entry(id: &str, kind: &str) -> Value {
    json!({
        "id": id,
        "companyId": "c_synthetic01",
        "direction": "incoming",
        "type": kind,
        "senderId": "0106:00000001",
        "readAt": null,
        "createdAt": "2026-11-03T09:30:00Z",
    })
}

/// The team's companies: one that receives over Peppol and one that only sends.
fn companies() -> Value {
    json!({ "success": true, "companies": [
        { "id": "c_synthetic01", "name": "Synthetische Studievereniging", "enterpriseNumberScheme": "0106",
          "enterpriseNumber": "00000002", "vatNumber": "NL000000002B01", "isSmpRecipient": true },
        { "id": "c_synthetic02", "name": "Synthetische Commissie", "enterpriseNumberScheme": "0106",
          "enterpriseNumber": "00000003", "vatNumber": "NL000000003B01", "isSmpRecipient": false },
    ] })
}

/// Fakes OpenBao, then Recommand's webhooks with `webhooks` before the rest.
fn fake(webhooks: impl Into<client::FakeHandler>) -> client::HttpFake {
    let openbao = laravel::config()
        .section::<app::config::services::OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with(&format!("{API}/v1/webhooks"), webhooks)
        .with(&format!("{API}/v1/companies"), companies())
}

/// Fakes Recommand for a link, with `listed` as the team's companies.
fn recommand_listing(listed: Value) -> client::HttpFake {
    let openbao = laravel::config()
        .section::<app::config::services::OpenBao>()
        .address
        .trim_end_matches('/')
        .to_owned();
    client::fake()
        .allow_stray_requests([format!("{openbao}/*")])
        .with(&format!("{API}/v1/companies"), listed)
        .with(&format!("{API}/core/oauth/token"), tokens(REFRESH, &[(TEAM, SCOPES)]))
        .with(&format!("{API}/core/oauth/revoke"), json!({}))
}

/// Fakes Recommand with `token` at its token endpoint, `inbox` and the raw XML of every document.
fn recommand(token: impl Into<client::FakeHandler>, inbox: Vec<Value>, xml: &str) -> client::HttpFake {
    fake(json!({ "success": true, "webhook": { "id": WEBHOOK } }))
        .with(&format!("{API}/core/oauth/token"), token)
        .with(&format!("{API}/core/oauth/revoke"), json!({}))
        .with(
            &format!("{API}/v1/inbox"),
            json!({ "success": true, "documents": inbox }),
        )
        .with(
            &format!("{API}/v1/documents/*/mark-as-read"),
            json!({ "success": true }),
        )
        .with(&format!("{API}/v1/documents/*"), xml.to_owned())
}

/// Gives the vereniging a KvK number, so it may link Peppol.
async fn with_kvk(vereniging: VerenigingId) -> laravel::Result<()> {
    vereniging
        .scope(async || {
            let mut row = Vereniging::find_or_fail(vereniging).await?;
            update!(row {
                kvk_number: Some("00000002".to_owned())
            })
            .await
            .map(drop)
        })
        .await
}

fn authorization(response: &TestResponse) -> HashMap<String, String> {
    let location = response.header("location").expect("a redirect to Recommand");
    assert!(location.starts_with(&format!("{AUTHORIZE}?")), "{location}");
    url::Url::parse(location)
        .expect("a URL")
        .query_pairs()
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect()
}

/// Starts a link for `pen` and returns Recommand's answer at the callback with `query`, which may
/// name `{state}`.
async fn link(app: &Application, a: VerenigingId, pen: &app::models::User, query: &str) -> TestResponse {
    let start = as_user(app.post(RECOMMAND), a, pen).await;
    let state = authorization(&start)["state"].clone();
    as_user(
        app.get(format!("{RECOMMAND}/callback?{}", query.replace("{state}", &state)))
            .with_cookies_from(&start),
        a,
        pen,
    )
    .await
}

const ANSWER: &str = "code=SyntheticCode01&state={state}&iss=https%3A%2F%2Fapp.recommand.eu";

async fn outcome(app: &Application, back: &TestResponse, a: VerenigingId, pen: &app::models::User) -> Value {
    back.assert_redirect_to(SETTINGS);
    let page = as_user(app.get(SETTINGS).with_cookies_from(back), a, pen).await;
    page.assert_inertia().page().flash["recommand"].clone()
}

async fn connection(a: VerenigingId) -> laravel::Result<Option<RecommandConnection>> {
    a.scope(async || RecommandConnection::of(a).await).await
}

async fn received(a: VerenigingId) -> laravel::Result<Vec<RecommandDocument>> {
    a.scope(async || {
        RecommandDocument::query()
            .order_by(RecommandDocument::id.asc())
            .get()
            .await
    })
    .await
}

async fn documents(a: VerenigingId) -> laravel::Result<Vec<Document>> {
    a.scope(async || Document::query().get().await).await
}

/// Links Recommand for `pen` of `a`, with a KvK number, without running the first fetch.
async fn linked(app: &Application, a: VerenigingId, pen: &app::models::User) -> laravel::Result<RecommandConnection> {
    with_kvk(a).await?;
    let _queue = queue::fake();
    let _http = recommand(tokens(REFRESH, &[(TEAM, SCOPES)]), vec![], "");
    let back = link(app, a, pen, ANSWER).await;
    assert_eq!(outcome(app, &back, a, pen).await, "connected");
    Ok(connection(a).await?.expect("a connection"))
}

// NOTE: Recommand docs, "OAuth for apps": a public client named by its metadata document, PKCE
// S256, the code exchanged with the verifier and no secret, `iss` checked (RFC 9207).
#[laravel::test]
async fn the_penningmeester_links_recommand_and_the_token_stays_encrypted(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    with_kvk(a).await?;
    let queue = queue::fake();
    let http = recommand(tokens(REFRESH, &[(TEAM, SCOPES)]), vec![], "");

    let start = as_user(app.post(RECOMMAND), a, &pen).await;
    let request = authorization(&start);
    assert!(request["client_id"].ends_with("/api/oauth/recommand/client.json"));
    assert_eq!(request["response_type"], "code");
    assert_eq!(request["scope"], SCOPES);
    assert_eq!(request["code_challenge_method"], "S256");
    assert!(request["redirect_uri"].ends_with("/integrations/recommand/callback"));
    let challenge = request["code_challenge"].clone();
    let back = as_user(
        app.get(format!(
            "{RECOMMAND}/callback?{}",
            ANSWER.replace("{state}", &request["state"])
        ))
        .with_cookies_from(&start),
        a,
        &pen,
    )
    .await;
    assert_eq!(outcome(&app, &back, a, &pen).await, "connected");

    // NOTE: RFC 7636 section 4.6: the verifier sent with the code hashes to the challenge.
    http.assert_sent(|sent: &Request| {
        let verifier = sent.data()["code_verifier"].as_str().unwrap_or_default().to_owned();
        sent.method() == Method::POST
            && sent.url() == format!("https://{API}/core/oauth/token")
            && sent.data()["grant_type"] == "authorization_code"
            && sent.data()["client_id"] == request["client_id"].as_str()
            && sent.data().get("client_secret").is_none()
            && sent.header("authorization").is_none()
            && URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes())) == challenge
    });
    assert_eq!(
        queue.pushed::<RecommandFetch>().len(),
        1,
        "the first fetch starts at once"
    );
    let stored = connection(a).await?.expect("a connection");
    assert_eq!(stored.team_id, TEAM);
    assert_eq!(stored.connected_by, pen.id);
    assert!(
        !stored
            .refresh_token
            .windows(REFRESH.len())
            .any(|part| part == REFRESH.as_bytes())
    );
    assert_eq!(
        a.scope(async || stored.decrypt_text("refresh_token", &stored.refresh_token).await)
            .await?,
        REFRESH
    );
    assert_eq!(actions(a, AuditAction::RecommandConnected).await?, 1);

    let page = as_user(app.get(SETTINGS), a, &pen).await;
    let inertia = page.assert_inertia();
    let details = inertia.prop("details").cloned().expect("the connection");
    assert_eq!(details["team"], "Synthetische Studievereniging");
    assert!(details.get("webhook").is_none(), "the penningmeester copies no webhook");
    let secret = a
        .scope(async || stored.decrypt_text("webhook_secret", &stored.webhook_secret).await)
        .await?;
    assert_eq!(secret.len(), 64);
    assert!(!page.text().contains(REFRESH), "the page holds the token");
    assert!(!page.text().contains(&secret), "the page holds the webhook secret");

    Ok(())
}

// NOTE: RFC 6749 section 10.12 and RFC 9207 section 2: an answer without this session's state, or
// from another issuer, links nothing.
#[laravel::test]
async fn an_answer_with_another_state_or_issuer_links_nothing(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    with_kvk(a).await?;
    let _queue = queue::fake();
    let http = recommand(tokens(REFRESH, &[(TEAM, SCOPES)]), vec![], "");

    let forged = link(
        &app,
        a,
        &pen,
        "code=SyntheticCode01&state=forged&iss=https%3A%2F%2Fapp.recommand.eu",
    )
    .await;
    assert_eq!(outcome(&app, &forged, a, &pen).await, "invalid");
    let other = link(
        &app,
        a,
        &pen,
        "code=SyntheticCode01&state={state}&iss=https%3A%2F%2Fevil.example.test",
    )
    .await;
    assert_eq!(outcome(&app, &other, a, &pen).await, "invalid");
    let denied = link(
        &app,
        a,
        &pen,
        "error=access_denied&state={state}&iss=https%3A%2F%2Fapp.recommand.eu",
    )
    .await;
    assert_eq!(outcome(&app, &denied, a, &pen).await, "denied");

    http.assert_not_sent(|sent: &Request| sent.url().contains("oauth/token"));
    assert!(connection(a).await?.is_none());

    Ok(())
}

// NOTE: Recommand docs, "OAuth for apps": the user ticks one or more teams and the permissions per
// team; a grant OpenCash does not keep is revoked at once.
#[laravel::test]
async fn a_grant_of_two_teams_or_too_few_permissions_links_nothing(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    with_kvk(a).await?;
    let _queue = queue::fake();
    {
        let http = recommand(
            tokens(REFRESH, &[(TEAM, SCOPES), ("team_synthetic02", SCOPES)]),
            vec![],
            "",
        );
        assert_eq!(
            outcome(&app, &link(&app, a, &pen, ANSWER).await, a, &pen).await,
            "teams"
        );
        http.assert_sent(|sent: &Request| {
            sent.url() == format!("https://{API}/core/oauth/revoke") && sent.data()["token"] == REFRESH
        });
    }
    {
        let _http = recommand(tokens(REFRESH, &[(TEAM, "exchange.documents.read")]), vec![], "");
        assert_eq!(
            outcome(&app, &link(&app, a, &pen, ANSWER).await, a, &pen).await,
            "scopes"
        );
    }
    {
        let _http = recommand(
            client::response().status(400).json(json!({ "error": "invalid_grant" })),
            vec![],
            "",
        );
        assert_eq!(
            outcome(&app, &link(&app, a, &pen, ANSWER).await, a, &pen).await,
            "refused"
        );
    }
    {
        let _http = recommand(client::failed_connection(), vec![], "");
        assert_eq!(
            outcome(&app, &link(&app, a, &pen, ANSWER).await, a, &pen).await,
            "unreachable"
        );
    }
    assert!(connection(a).await?.is_none());

    Ok(())
}

// NOTE: NL PASR §1 and decision of 2026-12-20 on #1155: Peppol only with a KvK number or btw-id.
#[laravel::test]
async fn a_vereniging_without_kvk_number_or_btw_id_cannot_link_and_is_told_to_upload(
    app: Application,
) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let http = recommand(tokens(REFRESH, &[(TEAM, SCOPES)]), vec![], "");

    as_user(app.post(RECOMMAND), a, &pen).await.assert_status(422);
    let catalogue = as_user(app.get("/settings/koppelingen"), a, &pen).await;
    let cards = catalogue
        .assert_inertia()
        .prop("integrations")
        .cloned()
        .expect("the cards");
    let card = cards
        .as_array()
        .and_then(|cards| cards.iter().find(|card| card["slug"] == "recommand"))
        .expect("a Recommand card");
    assert_eq!(card["eligible"], false);
    assert_eq!(card["kind"], "facturen");

    http.assert_not_sent(|sent: &Request| sent.url().contains("recommand.eu"));
    assert!(connection(a).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn only_the_penningmeester_links_fetches_and_unlinks(app: Application) -> laravel::Result<()> {
    let cast = Cast::new(&app, "A").await?;
    with_kvk(cast.id).await?;
    let _queue = queue::fake();
    let _http = recommand(tokens(REFRESH, &[(TEAM, SCOPES)]), vec![], "");
    for user in [&cast.bestuurslid, &cast.kascommissie, &cast.aspirant, &cast.lid] {
        as_user(app.post(RECOMMAND), cast.id, user).await.assert_forbidden();
        as_user(app.post(format!("{RECOMMAND}/fetch")), cast.id, user)
            .await
            .assert_forbidden();
        as_user(app.delete(RECOMMAND), cast.id, user).await.assert_forbidden();
    }
    let back = link(&app, cast.id, &cast.pen, ANSWER).await;
    assert_eq!(outcome(&app, &back, cast.id, &cast.pen).await, "connected");
    // A bestuurslid sees the page.
    let page = as_user(app.get(SETTINGS), cast.id, &cast.bestuurslid).await;
    assert!(
        page.assert_inertia()
            .prop("details")
            .is_some_and(|details| !details.is_null())
    );

    Ok(())
}

// NOTE: Recommand docs, "Receiving documents": fetch each unread document, process it, mark it read;
// "Best Practices": a document id seen again is processed once.
#[laravel::test]
async fn a_fetch_keeps_each_e_invoice_once_in_te_verwerken_and_marks_it_read(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    let (b, pen_b) = vereniging(&app, "B").await?;
    linked(&app, a, &pen).await?;
    let inbox = vec![
        entry("doc_synthetic01", "invoice"),
        entry("doc_synthetic02", "messageLevelResponse"),
    ];
    let http = recommand(
        tokens(NEXT_REFRESH, &[(TEAM, SCOPES)]),
        inbox,
        &invoice("F-2026-0042", None),
    );

    RecommandConnection::fetch(a).await?;

    let kept = documents(a).await?;
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].cents.map(|cents| cents.get()), Some(17_550));
    assert_eq!(kept[0].journal_entry_id, None, "nothing is booked");
    assert_eq!(kept[0].uploaded_by, pen.id);
    let records = received(a).await?;
    assert_eq!(
        records.iter().map(|record| record.outcome).collect::<Vec<_>>(),
        [ReceivedOutcome::Kept, ReceivedOutcome::Skipped]
    );
    assert_eq!(records[0].document_id, Some(kept[0].id));
    http.assert_sent(|sent: &Request| {
        sent.url() == format!("https://{API}/v1/documents/doc_synthetic01")
            && sent.has_header("accept", "application/xml")
            && sent.has_header("recommand-team", TEAM)
            && sent.has_header("authorization", &format!("Bearer {ACCESS}"))
    });
    for id in ["doc_synthetic01", "doc_synthetic02"] {
        http.assert_sent(|sent: &Request| {
            sent.method() == Method::POST && sent.url() == format!("https://{API}/v1/documents/{id}/mark-as-read")
        });
    }
    // The refresh token rotated, and the new one is kept.
    let stored = connection(a).await?.expect("a connection");
    assert_eq!(
        a.scope(async || stored.decrypt_text("refresh_token", &stored.refresh_token).await)
            .await?,
        NEXT_REFRESH
    );
    assert_eq!(stored.fetch_outcome, Some(FetchOutcome::Fetched));
    let inbox = as_user(app.get("/documenten"), a, &pen).await;
    inbox.assert_inertia().equals("inbox.0.cents", 17_550);
    let page = as_user(app.get(SETTINGS), a, &pen).await;
    let details = page.assert_inertia().prop("details").cloned().expect("the connection");
    assert_eq!(details["peppolId"], "0106:00000002", "only the company that receives");
    // NOTE: Recommand OpenAPI, `POST /api/v1/webhooks`: the URL, and the secret that signs calls.
    let secret = a
        .scope(async || stored.decrypt_text("webhook_secret", &stored.webhook_secret).await)
        .await?;
    let registration = format!("/api/webhooks/recommand/{}", stored.id);
    http.assert_sent(|sent: &Request| {
        sent.method() == Method::POST
            && sent.url() == format!("https://{API}/v1/webhooks")
            && sent.has_header("recommand-team", TEAM)
            && sent.data()["secret"] == secret.as_str()
            && sent.data()["url"]
                .as_str()
                .is_some_and(|url| url.ends_with(&registration))
    });
    assert_eq!(stored.webhook_id.as_deref(), Some(WEBHOOK));

    // A second fetch of the same inbox, as when marking read failed, keeps nothing twice, and
    // registers no second webhook.
    RecommandConnection::fetch(a).await?;
    assert_eq!(documents(a).await?.len(), 1);
    assert_eq!(received(a).await?.len(), 2);
    let registrations = http
        .sent()
        .iter()
        .filter(|sent| sent.method() == Method::POST && sent.url().ends_with("/v1/webhooks"))
        .count();
    assert_eq!(registrations, 1);

    // Nothing reached the other vereniging.
    assert!(documents(b).await?.is_empty());
    assert!(received(b).await?.is_empty());
    let other = as_user(app.get(SETTINGS), b, &pen_b).await;
    assert_eq!(other.assert_inertia().prop("details").cloned(), Some(Value::Null));

    Ok(())
}

// NOTE: EN 16931 BT-1 within the seller's context: the invoice uploaded before is the same one.
#[laravel::test]
async fn an_e_invoice_uploaded_already_or_refused_by_the_reader_is_recorded_not_kept(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    let (a, pen) = vereniging(&app, "A").await?;
    linked(&app, a, &pen).await?;
    let xml = invoice("F-2026-0042", None);
    app.post("/documenten")
        .acting_as(&pen)
        .with_session(session(a))
        .attach(
            "files[]",
            laravel::http::client::Attachment::from_data(xml.clone().into_bytes(), "factuur.xml"),
        )
        .await
        .assert_redirect();
    {
        let _http = recommand(
            tokens(NEXT_REFRESH, &[(TEAM, SCOPES)]),
            vec![entry("doc_synthetic01", "invoice")],
            &xml,
        );
        RecommandConnection::fetch(a).await?;
    }
    {
        let unbalanced = xml.replace(
            "<cbc:PayableAmount currencyID=\"EUR\">175.50</cbc:PayableAmount>",
            "<cbc:PayableAmount currencyID=\"EUR\">175.51</cbc:PayableAmount>",
        );
        let _http = recommand(
            tokens(NEXT_REFRESH, &[(TEAM, SCOPES)]),
            vec![entry("doc_synthetic03", "invoice")],
            &unbalanced.replace("F-2026-0042", "F-2026-0043"),
        );
        RecommandConnection::fetch(a).await?;
    }

    assert_eq!(documents(a).await?.len(), 1, "only the upload is kept");
    let records = received(a).await?;
    assert_eq!(records[0].outcome, ReceivedOutcome::Duplicate);
    assert_eq!(records[1].outcome, ReceivedOutcome::Refused);
    assert!(
        records[1]
            .reason
            .as_deref()
            .is_some_and(|reason| reason.starts_with("invoice"))
    );
    let page = as_user(app.get(SETTINGS), a, &pen).await;
    let details = page.assert_inertia().prop("details").cloned().expect("the connection");
    assert_eq!(details["refused"][0]["sender"], "0106:00000001");

    Ok(())
}

// NOTE: Recommand docs, "OAuth for apps", "Troubleshooting": `invalid_grant` when the refresh token
// expired or the user lost access; reliability.md: an outage shows as such, never as an empty list.
#[laravel::test]
async fn a_refused_grant_asks_to_link_again_and_an_outage_shows(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    linked(&app, a, &pen).await?;
    {
        let _http = recommand(client::failed_connection(), vec![], "");
        assert!(RecommandConnection::fetch(a).await.is_err());
    }
    let page = as_user(app.get(SETTINGS), a, &pen).await;
    let inertia = page.assert_inertia();
    assert_eq!(
        inertia.prop("details").cloned().expect("details")["outcome"],
        "unreachable"
    );
    assert_eq!(
        inertia.prop("integration").cloned().expect("integration")["status"],
        "connected"
    );
    {
        let _http = recommand(
            client::response().status(400).json(json!({ "error": "invalid_grant" })),
            vec![],
            "",
        );
        assert!(RecommandConnection::fetch(a).await.is_err());
    }
    let page = as_user(app.get(SETTINGS), a, &pen).await;
    let inertia = page.assert_inertia();
    assert_eq!(inertia.prop("details").cloned().expect("details")["relink"], true);
    assert_eq!(
        inertia.prop("integration").cloned().expect("integration")["status"],
        "attention"
    );
    // A refused grant is not spent again until the penningmeester links once more.
    let http = recommand(tokens(NEXT_REFRESH, &[(TEAM, SCOPES)]), vec![], "");
    RecommandConnection::fetch(a).await?;
    http.assert_not_sent(|sent: &Request| sent.url().contains("recommand.eu"));

    Ok(())
}

fn signature(secret: &str, body: &str) -> String {
    let key = aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA256, secret.as_bytes());
    let tag = aws_lc_rs::hmac::sign(&key, body.as_bytes());
    let hex: String = tag.as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256={hex}")
}

// NOTE: Recommand docs, "Working with webhooks", "Verifying Webhook Signatures": HMAC-SHA256 of the
// raw body in `X-Signature`; the call only queues a fetch, which asks Recommand itself.
#[laravel::test]
async fn a_signed_webhook_queues_a_fetch_and_a_forged_one_nothing(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    let stored = linked(&app, a, &pen).await?;
    let secret = a
        .scope(async || stored.decrypt_text("webhook_secret", &stored.webhook_secret).await)
        .await?;
    let body = json!({ "eventType": "document.received", "documentId": "doc_synthetic01", "teamId": TEAM, "companyId": "c_synthetic01" })
        .to_string();
    let path = format!("/api/webhooks/recommand/{}", stored.id);
    let queue = queue::fake();

    app.post(&path)
        .header("x-signature", "sha256=00")
        .header("content-type", "application/json")
        .body(body.clone())
        .await
        .assert_status(401);
    app.post(&path)
        .header("x-signature", signature("another-secret", &body))
        .header("content-type", "application/json")
        .body(body.clone())
        .await
        .assert_status(401);
    app.post(format!("/api/webhooks/recommand/{}", stored.id + 1))
        .header("x-signature", signature(&secret, &body))
        .header("content-type", "application/json")
        .body(body.clone())
        .await
        .assert_status(401);
    assert!(queue.pushed::<RecommandFetch>().is_empty());

    app.post(&path)
        .header("x-signature", signature(&secret, &body))
        .header("content-type", "application/json")
        .body(body.clone())
        .await
        .assert_ok();
    let pushed = queue.pushed::<RecommandFetch>();
    assert_eq!(pushed.len(), 1);
    assert_eq!(pushed[0].vereniging, a);

    Ok(())
}

// NOTE: Recommand docs, "OAuth for apps", "Ending access": revoking the refresh token ends the grant.
#[laravel::test]
async fn unlinking_revokes_the_grant_and_keeps_what_was_read(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    linked(&app, a, &pen).await?;
    {
        let _http = recommand(tokens(REFRESH, &[(TEAM, SCOPES)]), vec![], "");
        RecommandConnection::fetch(a).await?;
    }
    let http = recommand(tokens(NEXT_REFRESH, &[(TEAM, SCOPES)]), vec![], "");

    as_user(app.delete(RECOMMAND), a, &pen)
        .await
        .assert_redirect_to(SETTINGS);

    // NOTE: Recommand OpenAPI, `DELETE /api/v1/webhooks/{webhookId}`.
    http.assert_sent(|sent: &Request| {
        sent.method() == Method::DELETE
            && sent.url() == format!("https://{API}/v1/webhooks/{WEBHOOK}")
            && sent.has_header("recommand-team", TEAM)
    });
    // The refresh token spent on the deletion rotated; its successor is the one revoked.
    http.assert_sent(|sent: &Request| {
        sent.url() == format!("https://{API}/core/oauth/revoke") && sent.data()["token"] == NEXT_REFRESH
    });
    assert!(connection(a).await?.is_none());
    assert_eq!(actions(a, AuditAction::RecommandDisconnected).await?, 1);

    Ok(())
}

// NOTE: no specification governs this: our own design. A registration Recommand refused is tried
// again by the next fetch, and the fetch shows the refusal meanwhile.
#[laravel::test]
async fn a_webhook_registration_that_failed_is_tried_again_by_the_next_fetch(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    linked(&app, a, &pen).await?;
    {
        let _http = fake(client::response().status(503).json(json!({ "success": false })))
            .with(
                &format!("{API}/core/oauth/token"),
                tokens(NEXT_REFRESH, &[(TEAM, SCOPES)]),
            )
            .with(&format!("{API}/v1/inbox"), json!({ "success": true, "documents": [] }));
        assert!(RecommandConnection::fetch(a).await.is_err());
    }
    let stored = connection(a).await?.expect("a connection");
    assert_eq!(stored.webhook_id, None);
    assert_eq!(stored.fetch_outcome, Some(FetchOutcome::Unreachable));

    let _http = recommand(tokens(REFRESH, &[(TEAM, SCOPES)]), vec![], "");
    RecommandConnection::fetch(a).await?;
    let stored = connection(a).await?.expect("a connection");
    assert_eq!(stored.webhook_id.as_deref(), Some(WEBHOOK));
    assert_eq!(stored.fetch_outcome, Some(FetchOutcome::Fetched));

    Ok(())
}

// NOTE: Recommand docs, "OAuth for apps", "A client ID metadata document": no secret, the redirect
// URI, `token_endpoint_auth_method` none, and `client_id` the URL it is served from.
#[laravel::test]
async fn the_client_metadata_document_names_a_public_client(app: Application) -> laravel::Result<()> {
    let response = app.get("/api/oauth/recommand/client.json").await;
    response.assert_ok();
    let document: Value = serde_json::from_str(&response.text())?;
    assert!(
        document["client_id"]
            .as_str()
            .is_some_and(|id| id.ends_with("/api/oauth/recommand/client.json"))
    );
    assert_eq!(document["token_endpoint_auth_method"], "none");
    assert_eq!(document["grant_types"], json!(["authorization_code", "refresh_token"]));
    assert!(document.get("client_secret").is_none());
    assert!(response.text().len() < 5 * 1024);

    Ok(())
}

// NOTE: NL PASR §1: a Dutch end user receives on NL:KVK (0106) or NL:VAT (9944); a team whose
// receiving companies use neither of the vereniging's numbers is another organisation (#1263).
#[laravel::test]
async fn only_a_team_that_receives_on_the_vereniging_s_numbers_links(app: Application) -> laravel::Result<()> {
    let (a, pen) = vereniging(&app, "A").await?;
    with_kvk(a).await?;
    let _queue = queue::fake();
    let company = |scheme: &str, number: &str, receives: bool| {
        json!({ "id": "c_synthetic09", "name": "Synthetische Organisatie", "enterpriseNumberScheme": scheme,
                "enterpriseNumber": number, "isSmpRecipient": receives })
    };
    {
        // Another KvK number, and the vereniging's own number on a company that only sends.
        let http = recommand_listing(json!({ "success": true, "companies": [
            company("0106", "00000009", true),
            company("0106", "00000002", false),
        ] }));
        assert_eq!(
            outcome(&app, &link(&app, a, &pen, ANSWER).await, a, &pen).await,
            "otherCompany"
        );
        assert!(connection(a).await?.is_none());
        http.assert_sent(|sent: &Request| {
            sent.url() == format!("https://{API}/core/oauth/revoke") && sent.data()["token"] == REFRESH
        });
    }
    a.scope(async || Vereniging::set_btw_id(&pen, Some("NL000000009B01")).await)
        .await?;
    {
        let _http =
            recommand_listing(json!({ "success": true, "companies": [company("9944", "nl000000009b01", true)] }));
        assert_eq!(
            outcome(&app, &link(&app, a, &pen, ANSWER).await, a, &pen).await,
            "connected"
        );
    }

    Ok(())
}
