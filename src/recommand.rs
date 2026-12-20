// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Recommand, the Peppol service provider a vereniging contracts itself: the OAuth 2.1 flow through
//! which the penningmeester grants OpenCash its team, and the inbox calls OpenCash makes for it
//! (`docs/ARCHITECTURE.md` 5.3). OpenCash only reads documents and marks them read; it sends none.

use std::borrow::Cow;
use std::time::Duration;

use laravel::http::client::PendingRequest;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use url::Url;

use crate::outbound::{Answer, Api, Unanswered};
use crate::ponto::Pkce;

/// The issuer Recommand names in `iss` on the way back (RFC 9207 section 2).
pub const ISSUER: &str = "https://app.recommand.eu";
/// The permissions OpenCash asks: read the documents and mark them read, read the companies for
/// their Peppol IDs, and add and delete its own webhook; nothing else.
// NOTE: Recommand docs, "OAuth for apps", "Which permissions an app can get", and the OpenAPI
// security of `GET /api/v1/companies`, `POST /api/v1/webhooks` and `DELETE /api/v1/webhooks/{id}`.
pub const SCOPES: &str = "exchange.documents.read exchange.documents.mark_as_read exchange.companies.read \
                          exchange.webhooks.write exchange.webhooks.delete";
/// The path of the client ID metadata document under the app's address; its full URL is OpenCash's
/// client id at Recommand.
pub const CLIENT_DOCUMENT: &str = "/api/oauth/recommand/client.json";

const AUTHORIZE: &str = "https://app.recommand.eu/oauth/authorize";
/// The largest e-invoice OpenCash keeps is 10 MB (`Document::MAX_KILOBYTES`); the inbox lists
/// summaries only.
const API: Api = Api {
    base: Cow::Borrowed("https://app.recommand.eu/api"),
    client: None,
    wait: Duration::from_secs(10),
    max_bytes: 11 * 1024 * 1024,
    within: Duration::from_secs(30),
};

/// Why a call to Recommand gave no answer OpenCash can use. It names a status and Recommand's
/// error code, never a value of the answer.
#[derive(Debug, thiserror::Error)]
pub enum RecommandError {
    /// Recommand could not be reached.
    #[error("Recommand could not be reached")]
    Unreachable(#[source] laravel::http::client::Error),
    /// Recommand's answer took longer than the time allowed.
    #[error("Recommand's answer took longer than {0:?}")]
    Slow(Duration),
    /// Recommand answered with an error status.
    #[error("Recommand refused the request with status {status}, code {code:?}")]
    Refused {
        status: u16,
        /// The OAuth `error`, or the `code` of the API's error.
        code: Option<String>,
    },
    /// Recommand's answer is not the document the call expects; the field names it, never a value.
    #[error("Recommand's answer has no valid {0}")]
    Unreadable(&'static str),
}

impl From<Unanswered> for RecommandError {
    fn from(error: Unanswered) -> Self {
        match error {
            Unanswered::Unreachable(error) => Self::Unreachable(error),
            Unanswered::TooLarge(_) => Self::Unreadable("size"),
            Unanswered::Slow(within) => Self::Slow(within),
        }
    }
}

impl RecommandError {
    /// Says whether Recommand refused the grant: a refresh token that is spent, expired after 30
    /// days unused or revoked, or a user who left the team.
    // NOTE: Recommand docs, "OAuth for apps", "Troubleshooting": "invalid_grant from the token
    // endpoint: the code or refresh token is invalid, expired or already used, or the user lost the
    // access they granted"; a 401 `invalid_token` on the API means access ended.
    #[must_use]
    pub fn grant_refused(&self) -> bool {
        matches!(self, Self::Refused { code: Some(code), .. } if code == "invalid_grant" || code == "invalid_token")
    }
}

/// The tokens Recommand issues, with the teams the user granted.
#[derive(Deserialize)]
pub struct Tokens {
    /// Valid an hour.
    pub access_token: String,
    /// Rotated on every refresh, valid 30 days.
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub teams: Vec<Team>,
}

/// A team the user granted, with what OpenCash holds in it.
#[derive(Deserialize)]
pub struct Team {
    pub id: String,
    pub name: String,
    /// The permissions granted in this team, space-separated.
    #[serde(default)]
    pub scope: String,
}

impl Team {
    /// Says whether OpenCash holds every permission of [`SCOPES`] in this team.
    #[must_use]
    pub fn grants_scopes(&self) -> bool {
        let granted: Vec<&str> = self.scope.split_whitespace().collect();
        SCOPES.split(' ').all(|scope| granted.contains(&scope))
    }
}

/// A document of the inbox, as the inbox lists it; its content is fetched apart.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Received {
    pub id: String,
    /// `invoice`, `creditNote` or another kind of Peppol document.
    #[serde(rename = "type")]
    pub kind: String,
    /// The Peppol address of the sender, such as `0106:12345678`.
    #[serde(default)]
    pub sender_id: Option<String>,
}

#[derive(Deserialize)]
struct Inbox {
    #[serde(default)]
    success: bool,
    documents: Vec<Received>,
}

#[derive(Deserialize)]
struct Companies {
    #[serde(default)]
    success: bool,
    companies: Vec<Company>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Company {
    #[serde(default)]
    enterprise_number_scheme: Option<String>,
    #[serde(default)]
    enterprise_number: Option<String>,
    #[serde(default)]
    is_smp_recipient: bool,
}

#[derive(Deserialize)]
struct Created {
    #[serde(default)]
    success: bool,
    webhook: Webhook,
}

#[derive(Deserialize)]
struct Webhook {
    id: String,
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    code: Option<String>,
}

/// The code an error answer names, kept only when it is a short identifier, so no value of the
/// request reaches a log through it.
fn error_code(answer: &Answer) -> Option<String> {
    let body: ErrorBody = answer.json().ok()?;
    body.error
        .or(body.code)
        .filter(|code| code.len() <= 64 && code.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'))
}

/// What OpenCash calls the API with for one team: an access token, valid an hour, never stored.
pub struct Access {
    token: String,
    team: String,
}

impl Access {
    /// Wraps an access token Recommand issued for team `team`.
    #[must_use]
    pub fn new(token: String, team: String) -> Self {
        Self { token, team }
    }
}

/// Returns the URL that sends the penningmeester to Recommand to grant OpenCash the vereniging's
/// team. `client_id` is the URL of OpenCash's client ID metadata document.
///
/// # Errors
///
/// Returns [`RecommandError::Unreadable`] for an authorization endpoint that is no URL.
// NOTE: Recommand docs, "OAuth for apps", "Asking the user for access": `response_type=code`,
// `client_id`, `redirect_uri`, `code_challenge` with method S256 (required), `scope` and `state`.
pub fn authorization_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    pkce: &Pkce,
) -> Result<String, RecommandError> {
    let mut url = Url::parse(AUTHORIZE).map_err(|_| RecommandError::Unreadable("authorization URL"))?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("code_challenge", &pkce.challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("scope", SCOPES)
        .append_pair("state", state);

    Ok(url.into())
}

/// Exchanges the authorization code and its PKCE verifier for the tokens. OpenCash is a public
/// client, so no secret goes with it.
///
/// # Errors
///
/// Returns a [`RecommandError`] when Recommand refuses or does not answer.
// NOTE: Recommand docs, "OAuth for apps", "Getting tokens": `grant_type=authorization_code`,
// `client_id`, `code`, `code_verifier` and `redirect_uri`, within a minute.
pub async fn exchange(
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<Tokens, RecommandError> {
    let request = token_request().form([
        ("grant_type", "authorization_code"),
        ("client_id", client_id),
        ("code", code),
        ("code_verifier", verifier),
        ("redirect_uri", redirect_uri),
    ]);

    json(request, "token response").await
}

/// Spends a refresh token for a new access token and a new refresh token.
///
/// # Errors
///
/// Returns a [`RecommandError`] when Recommand refuses or does not answer.
// NOTE: Recommand docs, "OAuth for apps", "Refreshing": every refresh returns a new refresh token,
// valid 30 days, and a used one presented again ends the authorization, so the caller stores the
// new one before anything else.
pub async fn refresh(client_id: &str, refresh_token: &str) -> Result<Tokens, RecommandError> {
    let request = token_request().form([
        ("grant_type", "refresh_token"),
        ("client_id", client_id),
        ("refresh_token", refresh_token),
    ]);

    json(request, "token response").await
}

/// Ends the authorization a refresh token belongs to, with all its tokens.
///
/// # Errors
///
/// Returns a [`RecommandError`] when Recommand refuses or does not answer.
// NOTE: Recommand docs, "OAuth for apps", "Ending access" (RFC 7009 section 2): a refresh token
// ends its authorization, and the endpoint answers 200 for a token it does not know too.
pub async fn revoke(client_id: &str, refresh_token: &str) -> Result<(), RecommandError> {
    let request = API
        .request()
        .post("/core/oauth/revoke")
        .form([("client_id", client_id), ("token", refresh_token)]);

    send(request).await.map(drop)
}

/// Lists every unread document of the team's inbox, unpaginated.
///
/// # Errors
///
/// Returns a [`RecommandError`] when Recommand refuses or does not answer.
// NOTE: Recommand docs, "Receiving documents", "Option 2: Polling the Inbox": `GET /api/v1/inbox`
// returns every document not yet marked read, in `documents`; "OAuth for apps", "Calling the API":
// the team goes in `Recommand-Team`.
pub async fn inbox(access: &Access) -> Result<Vec<Received>, RecommandError> {
    let inbox: Inbox = json(api(access).get("/v1/inbox"), "inbox").await?;
    if !inbox.success {
        return Err(RecommandError::Unreadable("inbox"));
    }

    Ok(inbox.documents)
}

/// Fetches the raw UBL of document `id` as Recommand received it.
///
/// # Errors
///
/// Returns a [`RecommandError`] when Recommand refuses or does not answer.
// NOTE: Recommand docs, "Receiving documents", "Retrieving the Raw XML": `Accept: application/xml`
// on the get document endpoint returns only the raw UBL XML.
pub async fn xml(access: &Access, id: &str) -> Result<Vec<u8>, RecommandError> {
    let request = api(access)
        .accept("application/xml")
        .get("/v1/documents/{id}")
        .url_parameters([("id", id)]);

    Ok(send(request).await?.body)
}

/// Marks document `id` read, so it leaves the inbox.
///
/// # Errors
///
/// Returns a [`RecommandError`] when Recommand refuses or does not answer.
// NOTE: Recommand docs, "Receiving documents", "Marking Documents as Read": `POST
// /api/v1/documents/{id}/mark-as-read` with `{ "read": true }`.
pub async fn mark_read(access: &Access, id: &str) -> Result<(), RecommandError> {
    let request = api(access)
        .post("/v1/documents/{id}/mark-as-read")
        .url_parameters([("id", id)])
        .body(r#"{"read":true}"#, "application/json");

    send(request).await.map(drop)
}

/// Lists the Peppol IDs, `scheme:number`, of the team's companies that receive over Peppol.
///
/// # Errors
///
/// Returns a [`RecommandError`] when Recommand refuses or does not answer.
// NOTE: Recommand OpenAPI, `GET /api/v1/companies`: every company of the team, each with its
// `enterpriseNumberScheme` (a Peppol scheme such as 0106), `enterpriseNumber` and
// `isSmpRecipient`, false for a company that only sends.
pub async fn peppol_ids(access: &Access) -> Result<Vec<String>, RecommandError> {
    let listed: Companies = json(api(access).get("/v1/companies"), "companies").await?;
    if !listed.success {
        return Err(RecommandError::Unreadable("companies"));
    }

    Ok(listed
        .companies
        .into_iter()
        .filter(|company| company.is_smp_recipient)
        .filter_map(|company| {
            Some(format!(
                "{}:{}",
                company.enterprise_number_scheme?, company.enterprise_number?
            ))
        })
        .collect())
}

/// Registers a webhook that posts the team's events to `url`, signed with `secret`, and returns
/// its id.
///
/// # Errors
///
/// Returns a [`RecommandError`] when Recommand refuses or does not answer.
// NOTE: Recommand OpenAPI, `POST /api/v1/webhooks`: `url`, and `secret` to sign each delivery in
// `X-Signature` with HMAC-SHA256; without `companyId` it gets the events of every company.
pub async fn add_webhook(access: &Access, url: &str, secret: &str) -> Result<String, RecommandError> {
    let request = api(access)
        .post("/v1/webhooks")
        .json(serde_json::json!({ "url": url, "secret": secret }));
    let created: Created = json(request, "webhook").await?;
    if !created.success {
        return Err(RecommandError::Unreadable("webhook"));
    }

    Ok(created.webhook.id)
}

/// Deletes webhook `id`, so Recommand posts no more events to OpenCash.
///
/// # Errors
///
/// Returns a [`RecommandError`] when Recommand refuses or does not answer.
// NOTE: Recommand OpenAPI, `DELETE /api/v1/webhooks/{webhookId}`.
pub async fn delete_webhook(access: &Access, id: &str) -> Result<(), RecommandError> {
    let request = api(access).delete("/v1/webhooks/{id}").url_parameters([("id", id)]);

    send(request).await.map(drop)
}

/// Says whether `signature`, the `X-Signature` header of a webhook call, is `sha256=` and the hex
/// HMAC-SHA256 of `body` under `secret`, compared in constant time.
// NOTE: Recommand docs, "Working with webhooks", "Verifying Webhook Signatures": "an HMAC SHA-256
// signature of the exact raw request body", sent as `sha256=<hex digest>`.
#[must_use]
pub fn signed(secret: &[u8], body: &[u8], signature: &str) -> bool {
    let Some(tag) = signature.strip_prefix("sha256=").and_then(unhex) else {
        return false;
    };
    let key = aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA256, secret);

    aws_lc_rs::hmac::verify(&key, body, &tag).is_ok()
}

/// Reads lower- or upper-case hex.
fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok())
        .collect()
}

fn token_request() -> PendingRequest {
    API.request().post("/core/oauth/token")
}

fn api(access: &Access) -> PendingRequest {
    API.request()
        .token(&access.token)
        .header("Recommand-Team", access.team.as_str())
}

/// Sends a request and returns its successful answer, read within the caps of the API.
async fn send(request: PendingRequest) -> Result<Answer, RecommandError> {
    let answer = API.send::<RecommandError>(request).await?;
    if answer.successful() {
        return Ok(answer);
    }
    let error = RecommandError::Refused {
        status: answer.status.as_u16(),
        code: error_code(&answer),
    };
    // NOTE: reliability.md, "Observability": the log holds the status and Recommand's code, never
    // the body.
    tracing::warn!(error = %error, "Recommand refused a request");

    Err(error)
}

async fn json<T: DeserializeOwned>(request: PendingRequest, what: &'static str) -> Result<T, RecommandError> {
    send(request)
        .await?
        .json()
        .map_err(|_| RecommandError::Unreadable(what))
}
