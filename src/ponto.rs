// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! Ponto Connect v2 on the Isabel API Hub: the OAuth flow through which a vereniging links its
//! bank accounts, and the account-information calls OpenCash makes for it (`docs/ARCHITECTURE.md`
//! 5). OpenCash never initiates a payment.

use std::borrow::Cow;
use std::time::Duration;

use aws_lc_rs::digest::{SHA256, digest};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::config::Section;
use laravel::container::singleton;
use laravel::http::client::{self, Client, PendingRequest, reqwest};
use pkcs8::EncryptedPrivateKeyInfoRef;
use pkcs8::der::SecretDocument;
use pkcs8::der::pem::LineEnding;
use pkcs8::der::zeroize::Zeroizing;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::value::RawValue;
use url::Url;

use crate::config::ponto::{Ponto, Settings};
use crate::outbound::{Answer, Api, Unanswered};

mod transaction;
mod webhook;

pub use transaction::{Transaction, TransactionAttributes, cents};
pub use webhook::{Webhook, WebhookKeys};

/// The scopes OpenCash asks: account information, the organisation's name at user info, and a
/// refresh token. Never `pi`: OpenCash initiates no payment.
// NOTE: Ponto Connect v2 services, "Access Authorization", step 2 (docs/specs/ponto-connect).
pub const SCOPES: &str = "ai name offline_access";

/// The JSON:API media type of Ponto's answers (Ponto Connect v2 API reference).
const JSON_API: &str = "application/vnd.api+json";
/// The largest page Ponto gives (Ponto Connect v2 API reference, "Pagination").
const PAGE_LIMIT: &str = "100";
/// The header that keeps the API Hub from processing one POST twice.
const IDEMPOTENCY_KEY: &str = "ibanity-idempotency-key";

/// Why a call to Ponto gave no answer OpenCash can use. It names a status, Ponto's error code and
/// the `ibanity-request-id`, never a value of the answer.
#[derive(Debug, thiserror::Error)]
pub enum PontoError {
    /// This server has no Ponto Connect application.
    #[error("this server has no Ponto Connect application")]
    NotConfigured,
    /// Ponto could not be reached.
    #[error("Ponto could not be reached")]
    Unreachable(#[source] client::Error),
    /// Ponto's answer took longer than the time allowed.
    #[error("Ponto's answer took longer than {0:?}")]
    Slow(Duration),
    /// Ponto answered with an error status.
    #[error("Ponto refused the request with status {status}, code {code:?}, request {request_id:?}")]
    Refused {
        status: u16,
        /// The `code` of the first JSON:API error, or the OAuth `error`.
        code: Option<String>,
        request_id: Option<String>,
    },
    /// Ponto's answer is not the document the call expects; the field names it, never a value.
    #[error("Ponto's answer has no valid {0}")]
    Unreadable(&'static str),
    /// Ponto gave a transaction in another currency than the euro, which OpenCash does not book.
    #[error("Ponto gave a transaction in another currency than the euro")]
    ForeignCurrency,
    /// A webhook call fails a check of its signature; the field names the check.
    #[error("the webhook call fails the check of its {0}")]
    Unsigned(&'static str),
}

impl From<Unanswered> for PontoError {
    fn from(error: Unanswered) -> Self {
        match error {
            Unanswered::Unreachable(error) => Self::Unreachable(error),
            Unanswered::TooLarge(_) => Self::Unreadable("size"),
            Unanswered::Slow(within) => Self::Slow(within),
        }
    }
}

impl PontoError {
    /// Says whether Ponto refused a refresh token: revoked, expired after 90 days unused, or
    /// spent already.
    // NOTE: RFC 6749 section 5.2: a refresh with an invalid, expired or revoked grant answers
    // `invalid_grant`.
    #[must_use]
    pub fn grant_refused(&self) -> bool {
        matches!(self, Self::Refused { code: Some(code), .. } if code == "invalid_grant")
    }
}

/// The tokens Ponto issues.
#[derive(Deserialize)]
pub struct Tokens {
    /// Valid 30 minutes.
    pub access_token: String,
    /// Spent by its first use; absent for client credentials.
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// The scopes granted, space-separated.
    #[serde(default)]
    pub scope: String,
}

/// The organisation an access token belongs to.
#[derive(Debug, Deserialize)]
pub struct UserInfo {
    /// The organisation's id.
    pub sub: String,
    pub name: String,
}

/// An account in the integration's scope (Ponto Connect v2 API reference, "Account").
#[derive(Debug, Deserialize)]
pub struct Account {
    pub id: String,
    pub attributes: AccountAttributes,
    #[serde(default)]
    pub meta: AccountMeta,
}

/// The `meta` of an [`Account`], where Ponto writes when it last synchronized the account (Ponto
/// Connect v2 API reference, "List Accounts").
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountMeta {
    pub synchronized_at: Option<String>,
}

/// The attributes of an [`Account`] OpenCash reads.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountAttributes {
    /// The IBAN when `reference_type` is `IBAN`.
    pub reference: String,
    pub reference_type: String,
    pub currency: String,
    /// `checking`, `savings`, `securities`, `card` or `psp`.
    #[serde(default)]
    pub subtype: Option<String>,
    /// The bank's description of the account.
    #[serde(default)]
    pub description: Option<String>,
    /// When the bank's consent ends, as Ponto expects it.
    #[serde(default)]
    pub authorization_expiration_expected_at: Option<String>,
    /// Whether the bank no longer serves the account through Ponto.
    #[serde(default)]
    pub deprecated: bool,
    /// The booked balance, a JSON number read exactly by [`cents`].
    #[serde(default)]
    pub current_balance: Option<Box<RawValue>>,
}

/// The state of a synchronization Ponto runs with the bank.
#[derive(Debug, PartialEq, Eq)]
pub enum SynchronizationStatus {
    Pending,
    Running,
    Success,
    /// Failed, with Ponto's error codes.
    Error(Vec<String>),
}

#[derive(Deserialize)]
struct Document<T> {
    data: T,
}

#[derive(Deserialize)]
struct Reauthorization {
    links: ReauthorizationLinks,
}

#[derive(Deserialize)]
struct ReauthorizationLinks {
    redirect: String,
}

#[derive(Deserialize)]
struct Synchronization {
    id: String,
    attributes: SynchronizationAttributes,
}

#[derive(Deserialize)]
struct SynchronizationAttributes {
    status: String,
    #[serde(default)]
    errors: Vec<ErrorObject>,
}

/// A page of a JSON:API list.
#[derive(Deserialize)]
struct Page<T> {
    data: Vec<T>,
    #[serde(default)]
    links: Links,
    #[serde(default)]
    meta: Meta,
}

#[derive(Default, Deserialize)]
struct Links {
    next: Option<String>,
}

#[derive(Default, Deserialize)]
struct Meta {
    #[serde(default)]
    paging: Paging,
}

#[derive(Default, Deserialize)]
struct Paging {
    after: Option<String>,
}

impl<T> Page<T> {
    /// The cursor of the next page, when Ponto links one.
    fn next_after(&self) -> Option<String> {
        self.links.next.as_ref().and(self.meta.paging.after.clone())
    }
}

/// A JSON:API error answer, or an OAuth one.
#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    errors: Vec<ErrorObject>,
    #[serde(default)]
    error: Option<String>,
}

#[derive(Deserialize)]
struct ErrorObject {
    code: Option<String>,
}

/// The code an error answer names, kept only when it is a short identifier, so no value of the
/// request reaches a log through it.
fn error_code(answer: &Answer) -> Option<String> {
    let body: ErrorBody = answer.json().ok()?;
    body.errors
        .into_iter()
        .find_map(|error| error.code)
        .or(body.error)
        .filter(|code| code.len() <= 64 && code.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'))
}

/// What OpenCash calls the API with for one organisation: an access token, valid 30 minutes,
/// never stored.
pub struct Access(String);

impl Access {
    /// Wraps an access token Ponto issued.
    #[must_use]
    pub fn new(token: String) -> Self {
        Self(token)
    }
}

/// A PKCE pair: the verifier the session keeps and its S256 challenge.
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
}

impl Pkce {
    /// Makes a fresh verifier of 64 characters and its challenge.
    // NOTE: RFC 7636 sections 4.1 and 4.2: 43 to 128 unreserved characters, S256 challenge.
    #[must_use]
    pub fn new() -> Self {
        let verifier = laravel::str::random(64);
        let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, verifier.as_bytes()));

        Self { verifier, challenge }
    }
}

impl Default for Pkce {
    fn default() -> Self {
        Self::new()
    }
}

/// OpenCash's Ponto Connect application: mutual TLS with the application's certificate on every
/// call to the API Hub. Without `PONTO_CLIENT_ID` it holds nothing and linking a bank is off.
pub struct PontoClient {
    link: Option<Link>,
}

struct Link {
    api: Api,
    client_id: String,
    client_secret: String,
    application_id: String,
    authorization_url: String,
    /// The Isabel API Hub's keys that sign webhook calls, outside the Ponto Connect base.
    webhook_keys: String,
}

/// Why the Ponto application could not be set up; the server does not start then.
#[derive(Debug, thiserror::Error)]
pub enum PontoSetupError {
    #[error("Ponto is on (PONTO_CLIENT_ID is set) but these settings are missing: {}", .0.join(", "))]
    Missing(Vec<&'static str>),
    #[error("the Ponto certificate, key or CA chain file cannot be read")]
    Unreadable(#[from] std::io::Error),
    #[error("PONTO_PRIVATE_KEY_PATH holds no PKCS#8 private key")]
    Key,
    #[error(
        "PONTO_PRIVATE_KEY_PATH holds a key in the legacy OpenSSL format; convert it once with \
         `openssl pkcs8 -topk8 -v2 aes-256-cbc -in <key> -out <new key>`"
    )]
    LegacyKey,
    #[error("PONTO_PRIVATE_KEY_PASSPHRASE does not open the encrypted PONTO_PRIVATE_KEY_PATH")]
    Passphrase,
    #[error("the Ponto certificate and key, or the CA chain, are no valid PEM")]
    Certificate,
}

/// Builds the client from the configuration. `src/app.rs` resolves it at boot, so a missing
/// setting or an unreadable certificate stops the server.
#[singleton]
async fn ponto_client(config: Section<Ponto>) -> laravel::Result<PontoClient> {
    let link = match config.settings().map_err(PontoSetupError::Missing)? {
        Some(settings) => Some(Link::new(&settings)?),
        None => None,
    };

    Ok(PontoClient { link })
}

impl Link {
    // NOTE: Isabel API Hub, "Security": every call uses TLS with mutual authentication, the
    // application's certificate and private key.
    fn new(settings: &Settings<'_>) -> Result<Self, PontoSetupError> {
        let base = &laravel::config().app.base_path;
        let read = |path: &str| std::fs::read(base.join(path));
        let mut identity = Zeroizing::new(read(settings.certificate_path)?);
        identity.push(b'\n');
        let key = read(settings.private_key_path).map(Zeroizing::new)?;
        identity.extend_from_slice(private_key(&key, settings.private_key_passphrase)?.as_bytes());
        let identity = reqwest::Identity::from_pem(&identity).map_err(|_| PontoSetupError::Certificate)?;
        let roots = match settings.ca_chain_path {
            Some(path) => {
                reqwest::Certificate::from_pem_bundle(&read(path)?).map_err(|_| PontoSetupError::Certificate)?
            }
            None => Vec::new(),
        };
        let client = Client::new()
            .user_agent("OpenCash")
            .configure_transport(move |transport| {
                roots
                    .iter()
                    .fold(transport, |transport, root| {
                        transport.add_root_certificate(root.clone())
                    })
                    .identity(identity.clone())
                    .https_only(true)
                    .redirect(reqwest::redirect::Policy::none())
            });

        Ok(Self {
            api: Api {
                base: Cow::Owned(format!("{}/ponto-connect", settings.api_url)),
                client: Some(client),
                wait: Duration::from_secs(10),
                // A page of 100 transactions is well under a megabyte.
                max_bytes: 4 * 1024 * 1024,
                within: Duration::from_secs(30),
            },
            client_id: settings.client_id.to_owned(),
            client_secret: settings.client_secret.to_owned(),
            application_id: settings.application_id.to_owned(),
            authorization_url: settings.authorization_url.to_owned(),
            webhook_keys: format!("{}/webhooks/keys", settings.api_url),
        })
    }
}

/// Reads the private key as a PKCS#8 PEM, decrypting an encrypted one with `passphrase`.
fn private_key(pem: &[u8], passphrase: Option<&str>) -> Result<Zeroizing<String>, PontoSetupError> {
    let text = std::str::from_utf8(pem).map_err(|_| PontoSetupError::Key)?;
    // NOTE: RFC 8017 appendix A.1.2 and RFC 5958 section 2: the Isabel sandbox issues a PKCS#1 key
    // under OpenSSL's `Proc-Type` encryption header; OpenCash reads PKCS#8 keys only.
    if text.contains("-----BEGIN RSA PRIVATE KEY-----") {
        return Err(PontoSetupError::LegacyKey);
    }
    let (label, document) = SecretDocument::from_pem(text).map_err(|_| PontoSetupError::Key)?;
    let plain = match label {
        "PRIVATE KEY" => document,
        "ENCRYPTED PRIVATE KEY" => EncryptedPrivateKeyInfoRef::try_from(document.as_bytes())
            .map_err(|_| PontoSetupError::Key)?
            .decrypt(passphrase.ok_or(PontoSetupError::Passphrase)?)
            .map_err(|_| PontoSetupError::Passphrase)?,
        _ => return Err(PontoSetupError::Key),
    };

    plain
        .to_pem("PRIVATE KEY", LineEnding::LF)
        .map_err(|_| PontoSetupError::Key)
}

impl PontoClient {
    fn link(&self) -> Result<&Link, PontoError> {
        self.link.as_ref().ok_or(PontoError::NotConfigured)
    }

    /// Says whether this server has a Ponto Connect application.
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.link.is_some()
    }

    /// Returns the URL that sends the penningmeester to Ponto to link the vereniging's
    /// organisation and choose its bank accounts.
    ///
    /// # Errors
    ///
    /// Returns [`PontoError::NotConfigured`] without an application, and
    /// [`PontoError::Unreadable`] for a `PONTO_AUTHORIZATION_URL` that is no URL.
    // NOTE: Ponto Connect v2 services, "Access Authorization", step 2: `client_id`,
    // `redirect_uri`, `response_type`, `scope`, `state`, `code_challenge` with method S256, and
    // `language`.
    pub fn authorization_url(
        &self,
        redirect_uri: &str,
        state: &str,
        pkce: &Pkce,
        language: &str,
    ) -> Result<String, PontoError> {
        let link = self.link()?;
        let mut url = Url::parse(&link.authorization_url).map_err(|_| PontoError::Unreadable("authorization URL"))?;
        url.query_pairs_mut()
            .append_pair("client_id", &link.client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", SCOPES)
            .append_pair("state", state)
            .append_pair("code_challenge", &pkce.challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("language", language);

        Ok(url.into())
    }

    /// Exchanges the authorization code and its PKCE verifier for the tokens.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoError`] when Ponto refuses or does not answer.
    // NOTE: Ponto Connect v2 API reference, "Request Initial Tokens": the client's credentials by
    // Basic authentication, `grant_type=authorization_code`, `code`, `client_id`,
    // `redirect_uri` and `code_verifier`.
    pub async fn exchange(&self, code: &str, redirect_uri: &str, verifier: &str) -> Result<Tokens, PontoError> {
        let link = self.link()?;
        let request = token_request(link).form([
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", &link.client_id),
            ("redirect_uri", redirect_uri),
            ("code_verifier", verifier),
        ]);

        json(link, request, "token response").await
    }

    /// Spends a refresh token for a new access token and a new refresh token.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoError`] when Ponto refuses or does not answer.
    // NOTE: Ponto Connect v2 services, "Token Basics": a refresh token can be used only once, so
    // the caller stores the new one before anything else.
    pub async fn refresh(&self, refresh_token: &str) -> Result<Tokens, PontoError> {
        let link = self.link()?;
        let request = token_request(link).form([
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", &link.client_id),
        ]);

        json(link, request, "token response").await
    }

    /// Ends the integration of the organisation `organization` with a client token, which works
    /// without the refresh token, and so stops Ponto's billing of it.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoError`] when Ponto refuses or does not answer.
    // NOTE: Ponto Connect v2 API reference, "Delete Organization Integration" with a client
    // access token (`grant_type=client_credentials`).
    pub async fn revoke_integration(&self, organization: &str) -> Result<(), PontoError> {
        let link = self.link()?;
        let client: Tokens = json(
            link,
            token_request(link).form([("grant_type", "client_credentials")]),
            "client token",
        )
        .await?;
        let request = link
            .api
            .request()
            .accept(JSON_API)
            .token(&client.access_token)
            .delete("/organizations/{organization}/integration")
            .url_parameters([("organization", organization)]);

        send(link, request).await.map(drop)
    }

    /// Reads the organisation the access belongs to: its id and name.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoError`] when Ponto refuses or does not answer.
    pub async fn user_info(&self, access: &Access) -> Result<UserInfo, PontoError> {
        let link = self.link()?;
        json(link, api(link, access).get("/userinfo"), "user info").await
    }

    /// Reads every account in the integration's scope.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoError`] when Ponto refuses or does not answer.
    // NOTE: Ponto Connect v2 API reference, "List Accounts": cursor pages of at most 100, the next
    // one linked under `links.next`.
    pub async fn accounts(&self, access: &Access) -> Result<Vec<Account>, PontoError> {
        let link = self.link()?;
        let mut accounts = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let mut request = api(link, access).get("/accounts").query([("page[limit]", PAGE_LIMIT)]);
            if let Some(after) = &after {
                request = request.query([("page[after]", after.as_str())]);
            }
            let page: Page<Account> = json(link, request, "accounts").await?;
            after = page.next_after();
            accounts.extend(page.data);
            if after.is_none() {
                return Ok(accounts);
            }
        }
    }

    /// Reads every booked transaction of account `account`; never the pending ones, which Ponto
    /// gives for information only.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoError`] when Ponto refuses or does not answer.
    // NOTE: Ponto Connect v2 API reference, "List Transactions": cursor pages of at most 100, the
    // next one linked under `links.next`; services page, "Remark about pending transactions": "You
    // shall not consider them in your bookkeeping."
    pub async fn transactions(&self, access: &Access, account: &str) -> Result<Vec<Transaction>, PontoError> {
        let link = self.link()?;
        let mut transactions = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let mut request = api(link, access)
                .get("/accounts/{account}/transactions")
                .url_parameters([("account", account)])
                .query([("page[limit]", PAGE_LIMIT)]);
            if let Some(after) = &after {
                request = request.query([("page[after]", after.as_str())]);
            }
            let page: Page<Transaction> = json(link, request, "transactions").await?;
            after = page.next_after();
            transactions.extend(page.data);
            if after.is_none() {
                return Ok(transactions);
            }
        }
    }

    /// Asks Ponto to synchronize account `account` with the bank now, for a penningmeester who uses
    /// OpenCash at this moment from `customer_ip`, and returns the synchronization's id.
    /// `subtype` is `accountDetails` or `accountTransactions`.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoError`] when Ponto refuses (within 5 minutes of the last one, or past 50 a
    /// day) or does not answer.
    // NOTE: Ponto Connect v2 services, "Synchronizations": only while the customer actively uses
    // the software, with their genuine IP address; migration guide v2: `customerIpAddress` is
    // mandatory, at most 50 a day per account and 5 minutes apart.
    pub async fn synchronize(
        &self,
        access: &Access,
        account: &str,
        subtype: &str,
        customer_ip: &str,
    ) -> Result<String, PontoError> {
        let link = self.link()?;
        let request = post(api(link, access), "/synchronizations").body(
            serde_json::json!({
                "data": {
                    "type": "synchronization",
                    "attributes": {
                        "resourceType": "account",
                        "resourceId": account,
                        "subtype": subtype,
                        "customerIpAddress": customer_ip,
                    },
                },
            })
            .to_string(),
            JSON_API,
        );
        let created: Document<Synchronization> = json(link, request, "synchronization").await?;

        Ok(created.data.id)
    }

    /// Asks Ponto for the page where the customer renews the bank's consent for account `account`
    /// and returns its address; the bank sends the customer back to `redirect_uri`.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoError`] when Ponto refuses or does not answer, or the answer holds no link.
    // NOTE: Ponto Connect v2 services, "Account Reauthorization", and API reference, "Request Account
    // Reauthorization": one account per request, the customer may renew more at the bank.
    pub async fn reauthorization(
        &self,
        access: &Access,
        account: &str,
        redirect_uri: &str,
    ) -> Result<String, PontoError> {
        let link = self.link()?;
        let request = post(api(link, access), "/accounts/{account}/reauthorization-requests")
            .url_parameters([("account", account)])
            .body(
                serde_json::json!({
                    "data": { "type": "reauthorizationRequest", "attributes": { "redirectUri": redirect_uri } },
                })
                .to_string(),
                JSON_API,
            );
        let created: Document<Reauthorization> = json(link, request, "reauthorization request").await?;

        Ok(created.data.links.redirect)
    }

    /// Reads the state of synchronization `id`.
    ///
    /// # Errors
    ///
    /// Returns a [`PontoError`] when Ponto refuses or does not answer, or names a state the
    /// reference does not list.
    pub async fn synchronization(&self, access: &Access, id: &str) -> Result<SynchronizationStatus, PontoError> {
        let link = self.link()?;
        let request = api(link, access)
            .get("/synchronizations/{id}")
            .url_parameters([("id", id)]);
        let read: Document<Synchronization> = json(link, request, "synchronization").await?;
        let attributes = read.data.attributes;

        match attributes.status.as_str() {
            "pending" => Ok(SynchronizationStatus::Pending),
            "running" => Ok(SynchronizationStatus::Running),
            "success" => Ok(SynchronizationStatus::Success),
            "error" => Ok(SynchronizationStatus::Error(
                attributes.errors.into_iter().filter_map(|error| error.code).collect(),
            )),
            _ => Err(PontoError::Unreadable("synchronization status")),
        }
    }
}

fn token_request(link: &Link) -> PendingRequest {
    post(
        link.api
            .request()
            .accept(JSON_API)
            .basic_auth(&link.client_id, &link.client_secret),
        "/oauth2/token",
    )
}

/// Makes `request` a POST to `path` under a fresh idempotency key, so a request the transport sends
/// again is processed once.
// NOTE: Isabel API Hub API reference, "Idempotency": an optional `Ibanity-Idempotency-Key`, a UUID
// v4, on a POST or PATCH; a request whose key was processed before is not processed again.
fn post(request: PendingRequest, path: &str) -> PendingRequest {
    request
        .header(IDEMPOTENCY_KEY, laravel::str::uuid().to_string())
        .post(path)
}

fn api(link: &Link, access: &Access) -> PendingRequest {
    link.api.request().accept(JSON_API).token(&access.0)
}

/// Sends a request and returns its successful answer, read within the caps of the API.
async fn send(link: &Link, request: PendingRequest) -> Result<Answer, PontoError> {
    let answer = link.api.send::<PontoError>(request).await?;
    if answer.successful() {
        return Ok(answer);
    }
    let error = PontoError::Refused {
        status: answer.status.as_u16(),
        code: error_code(&answer),
        request_id: answer.header("ibanity-request-id").map(str::to_owned),
    };
    // NOTE: reliability.md, "Observability": the log holds the status, Ponto's code and the
    // request id, never the body.
    tracing::warn!(error = %error, "Ponto refused a request");

    Err(error)
}

async fn json<T: DeserializeOwned>(link: &Link, request: PendingRequest, what: &'static str) -> Result<T, PontoError> {
    send(link, request)
        .await?
        .json()
        .map_err(|_| PontoError::Unreadable(what))
}
