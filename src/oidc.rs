// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The OpenID Connect relying party of a vereniging's own issuer: discovery, the authorization
//! code flow with PKCE, and the checks of the ID token.
//!
//! laravel-rust 0.4's social login registers its drivers at boot with fixed endpoints, sends no
//! `nonce`, checks no ID token signature and fetches through a client without the SSRF rules a
//! customer's URL needs (`social-login.md`), so this client is OpenCash's own (ARCHITECTURE 4.4).

mod fetch;
mod jwt;

use laravel::errors::Status;
use laravel::http::client::PendingRequest;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

/// Why an issuer could not be connected or a sign-in through it was refused. It never holds a
/// token, a secret or a personal value.
#[derive(Debug, thiserror::Error, Status)]
pub enum OidcError {
    #[error("the address is no https address of a public host")]
    #[status(422)]
    UnsafeUrl,
    #[error("the issuer did not answer in time or with a usable response")]
    #[status(422)]
    Unreachable,
    #[error("the discovery document lacks or refuses what OpenCash needs: {0}")]
    #[status(422)]
    InvalidDiscovery(&'static str),
    #[error("the discovery document is not served at its own issuer")]
    #[status(422)]
    IssuerMismatch,
    #[error("the issuer refused the sign-in")]
    #[status(403)]
    Refused,
    #[error("the issuer's response failed a check: {0}")]
    #[status(403)]
    Invalid(&'static str),
}

/// An algorithm OpenCash accepts for an ID token signature.
// NOTE: RFC 8725 section 3.1 and ASVS 5.0 9.1.2: an explicit allowlist; HS* and `none` never, because
// an HS token is signed with the client secret (OIDC Core 1.0 section 10.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SigningAlg {
    RS256,
    PS256,
    ES256,
    ES384,
}

impl SigningAlg {
    const ALL: [Self; 4] = [Self::RS256, Self::PS256, Self::ES256, Self::ES384];

    fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|alg| alg.name() == name)
    }

    fn name(self) -> &'static str {
        match self {
            Self::RS256 => "RS256",
            Self::PS256 => "PS256",
            Self::ES256 => "ES256",
            Self::ES384 => "ES384",
        }
    }
}

/// What a discovery document says of an issuer, after every check.
#[derive(Debug)]
pub struct Discovery {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub userinfo_endpoint: String,
    pub jwks_uri: String,
    pub algorithms: Vec<SigningAlg>,
    /// RFC 9207 section 3: every authorization response carries `iss`.
    pub sends_iss: bool,
    /// The issuer lists `offline_access` in `scopes_supported`, so it can give a refresh token for it.
    pub offline_access: bool,
    /// The issuer lists Congressus's own `bank` scope, so it is a Congressus website.
    pub congressus: bool,
}

/// The part of a discovery document OpenCash reads (OpenID Connect Discovery 1.0 section 3).
#[derive(Deserialize)]
struct Document {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    userinfo_endpoint: Option<String>,
    jwks_uri: String,
    response_types_supported: Vec<String>,
    id_token_signing_alg_values_supported: Vec<String>,
    code_challenge_methods_supported: Option<Vec<String>>,
    token_endpoint_auth_methods_supported: Option<Vec<String>>,
    #[serde(default)]
    authorization_response_iss_parameter_supported: bool,
    #[serde(default)]
    scopes_supported: Vec<String>,
}

const WELL_KNOWN: &str = "/.well-known/openid-configuration";

/// Reads the discovery document at the address a penningmeester entered (a website, an issuer or
/// its discovery URL), then again at the issuer it names, and returns it when it names that issuer.
///
/// # Errors
///
/// Returns [`OidcError::UnsafeUrl`] for an address that is not https on a public host name,
/// [`OidcError::Unreachable`] when a document cannot be read, [`OidcError::IssuerMismatch`] when the
/// issuer does not serve a document naming itself, and [`OidcError::InvalidDiscovery`] when the
/// document lacks the code flow, PKCE S256, client_secret_basic or an accepted algorithm.
// NOTE: OpenID Connect Discovery 1.0 section 4.3: the `issuer` equals the URL the document was fetched
// from; the stored issuer is the document's, never what was typed (ASVS 5.0 10.5.3).
pub async fn discover(entered: &str) -> Result<Discovery, OidcError> {
    let entered = entered.trim();
    let entered = if entered.contains("://") {
        entered.to_owned()
    } else {
        format!("https://{entered}")
    };
    let base = entered
        .strip_suffix(WELL_KNOWN)
        .unwrap_or(&entered)
        .trim_end_matches('/');
    issuer_url(base)?;

    let mut document: Document = fetch::json(fetch::CLIENT.get(format!("{base}{WELL_KNOWN}"))).await?;
    if document.issuer != base {
        issuer_url(&document.issuer)?;
        let again: Document = fetch::json(fetch::CLIENT.get(format!("{}{WELL_KNOWN}", document.issuer)))
            .await
            .map_err(|_| OidcError::IssuerMismatch)?;
        if again.issuer != document.issuer {
            return Err(OidcError::IssuerMismatch);
        }
        document = again;
    }

    check(document)
}

/// Checks that an issuer identifier is an https URL with a host name and no query or fragment.
fn issuer_url(issuer: &str) -> Result<Url, OidcError> {
    let url = endpoint(issuer)?;
    if url.query().is_some() || url.fragment().is_some() {
        return Err(OidcError::UnsafeUrl);
    }
    Ok(url)
}

/// Checks that an endpoint is https on a domain name, never an address literal or credentials.
fn endpoint(address: &str) -> Result<Url, OidcError> {
    let url = Url::parse(address).map_err(|_| OidcError::UnsafeUrl)?;
    let named = matches!(url.host(), Some(url::Host::Domain(_)));
    if url.scheme() != "https" || !named || !url.username().is_empty() || url.password().is_some() {
        return Err(OidcError::UnsafeUrl);
    }
    Ok(url)
}

fn check(document: Document) -> Result<Discovery, OidcError> {
    for address in [
        &document.authorization_endpoint,
        &document.token_endpoint,
        &document.jwks_uri,
    ] {
        endpoint(address)?;
    }
    let userinfo_endpoint = document
        .userinfo_endpoint
        .ok_or(OidcError::InvalidDiscovery("userinfo_endpoint"))?;
    endpoint(&userinfo_endpoint)?;
    if !document.response_types_supported.iter().any(|kind| kind == "code") {
        return Err(OidcError::InvalidDiscovery("response_types_supported"));
    }
    // NOTE: RFC 7636 section 4.2 and RFC 9700 section 2.1.1: PKCE with S256; an issuer that lists its
    // methods must list S256.
    if document
        .code_challenge_methods_supported
        .is_some_and(|methods| !methods.iter().any(|method| method == "S256"))
    {
        return Err(OidcError::InvalidDiscovery("code_challenge_methods_supported"));
    }
    // NOTE: OpenID Connect Discovery 1.0 section 3: client_secret_basic is the default when the list
    // is absent.
    if document
        .token_endpoint_auth_methods_supported
        .is_some_and(|methods| !methods.iter().any(|method| method == "client_secret_basic"))
    {
        return Err(OidcError::InvalidDiscovery("token_endpoint_auth_methods_supported"));
    }
    let algorithms: Vec<SigningAlg> = SigningAlg::ALL
        .into_iter()
        .filter(|alg| {
            document
                .id_token_signing_alg_values_supported
                .iter()
                .any(|name| name == alg.name())
        })
        .collect();
    if algorithms.is_empty() {
        return Err(OidcError::InvalidDiscovery("id_token_signing_alg_values_supported"));
    }

    Ok(Discovery {
        issuer: document.issuer,
        authorization_endpoint: document.authorization_endpoint,
        token_endpoint: document.token_endpoint,
        userinfo_endpoint,
        jwks_uri: document.jwks_uri,
        algorithms,
        sends_iss: document.authorization_response_iss_parameter_supported,
        // NOTE: OIDC Discovery 1.0 section 3: a scope OIDC Core defines SHOULD be listed when it is
        // supported, so an issuer that does not list `offline_access` is not asked it; Google takes
        // `access_type=offline` instead (`authorization_url`).
        offline_access: document.scopes_supported.iter().any(|scope| scope == "offline_access"),
        // NOTE: Congressus kennisbank 2637210: `bank` is a scope of Congressus alone.
        congressus: document.scopes_supported.iter().any(|scope| scope == "bank"),
    })
}

/// The values one authorization request binds: `state`, `nonce` and the PKCE verifier.
#[derive(Debug, Serialize, Deserialize)]
pub struct Binding {
    pub state: String,
    pub nonce: String,
    pub verifier: String,
}

impl Binding {
    /// Draws a fresh state, nonce and PKCE verifier.
    pub fn new() -> Self {
        // NOTE: RFC 7636 section 4.1: a verifier of 43 to 128 unreserved characters with 256 bits of
        // entropy; 43 letters and digits from the OS CSPRNG carry 256 bits.
        Self {
            state: laravel::str::random(32),
            nonce: laravel::str::random(32),
            verifier: laravel::str::random(43),
        }
    }
}

impl Default for Binding {
    fn default() -> Self {
        Self::new()
    }
}

/// What a client sends to the issuer: its id and the callback it registered.
pub struct Client<'a> {
    pub id: &'a str,
    pub redirect_uri: &'a str,
}

/// Returns the authorization URL of the code flow with PKCE S256, `state` and `nonce`; with
/// `reauthenticate` the issuer signs the user in again, whatever session it holds, and with
/// `google_offline` Google gives a refresh token.
///
/// # Errors
///
/// Returns [`OidcError::UnsafeUrl`] when the stored endpoint no longer parses.
// NOTE: OIDC Core 1.0 section 3.1.2.1 and RFC 7636 section 4.3. `prompt=login` with `max_age=0` asks an
// active re-authentication and an `auth_time` in the ID token; Congressus supports both (kennisbank
// 18356268). Google, "OpenID Connect", "Authentication URI parameters" and "Refresh tokens": no refresh
// token "unless a value of `offline` is specified" for `access_type`, and only at the first code
// exchange, so `prompt=consent` asks a new one on each sign-in that wants it.
pub fn authorization_url(
    authorization_endpoint: &str,
    client: &Client<'_>,
    scopes: &str,
    binding: &Binding,
    reauthenticate: bool,
    google_offline: bool,
) -> Result<String, OidcError> {
    let mut url = endpoint(authorization_endpoint)?;
    let challenge = jwt::base64url(aws_lc_rs::digest::digest(
        &aws_lc_rs::digest::SHA256,
        binding.verifier.as_bytes(),
    ));
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", client.id)
        .append_pair("redirect_uri", client.redirect_uri)
        .append_pair("scope", scopes)
        .append_pair("state", &binding.state)
        .append_pair("nonce", &binding.nonce)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");
    let prompt = match (reauthenticate, google_offline) {
        (true, true) => Some("login consent"),
        (true, false) => Some("login"),
        (false, true) => Some("consent"),
        (false, false) => None,
    };
    if let Some(prompt) = prompt {
        url.query_pairs_mut().append_pair("prompt", prompt);
    }
    if reauthenticate {
        url.query_pairs_mut().append_pair("max_age", "0");
    }
    if google_offline {
        url.query_pairs_mut().append_pair("access_type", "offline");
    }

    Ok(url.into())
}

/// The token endpoint's answer (OIDC Core 1.0 section 3.1.3.3); a refresh token comes only when the
/// issuer grants one (RFC 6749 section 5.1).
#[derive(Deserialize)]
pub struct Tokens {
    pub access_token: String,
    pub id_token: String,
    pub refresh_token: Option<String>,
}

/// What the issuer answered to a refresh token.
#[derive(Debug, PartialEq, Eq)]
pub enum Standing {
    /// The issuer still admits the user, with the new refresh token when it rotated the old one.
    Admitted(Option<String>),
    /// The issuer refused the grant: it was revoked, or the user is no longer admitted.
    Revoked,
}

/// Exchanges the code for the tokens, authenticating with client_secret_basic.
///
/// # Errors
///
/// Returns [`OidcError::Refused`] when the issuer refuses the code or answers no tokens, and
/// [`OidcError::Unreachable`] when it does not answer.
// NOTE: RFC 6749 section 5.2: a refusal carries an `error` code; the log keeps it with the status, and
// never the `error_description`, which an issuer may fill with the request's values.
pub async fn exchange(
    token_endpoint: &str,
    client: &Client<'_>,
    secret: &str,
    code: &str,
    verifier: &str,
) -> Result<Tokens, OidcError> {
    let request = token_request(token_endpoint, client.id, secret)?.form([
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", client.redirect_uri),
        ("code_verifier", verifier),
    ]);

    let (status, body) = fetch::answer(request).await?;
    if !(200..300).contains(&status) {
        let answer = serde_json::from_slice::<Value>(&body).unwrap_or_default();
        let error = answer["error"]
            .as_str()
            .filter(|code| code.len() <= 64 && code.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'))
            .unwrap_or("none");
        tracing::info!(status, error = %error, "an issuer refused the code");
        return Err(OidcError::Refused);
    }

    serde_json::from_slice(&body).map_err(|_| OidcError::Refused)
}

/// Asks the issuer for a new access token with a refresh token, to learn whether it still admits
/// the user; the new access token itself is not used.
///
/// # Errors
///
/// Returns [`OidcError::Unreachable`] when the issuer does not answer, or answers anything but a
/// token or `invalid_grant`.
// NOTE: RFC 6749 sections 6 and 5.2: `invalid_grant` means the refresh token is invalid, expired or
// revoked; Congressus answers it once the member is no longer active (kennisbank 2743284). Section 6:
// a new refresh token in the answer replaces the old one.
pub async fn refresh(
    token_endpoint: &str,
    client_id: &str,
    secret: &str,
    refresh_token: &str,
) -> Result<Standing, OidcError> {
    let request = token_request(token_endpoint, client_id, secret)?
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh_token)]);
    let (status, body) = fetch::answer(request).await?;
    let answer = serde_json::from_slice::<Value>(&body).unwrap_or_default();
    if (200..300).contains(&status) {
        let rotated = answer["refresh_token"].as_str().map(str::to_owned);
        return Ok(Standing::Admitted(rotated));
    }
    if matches!(status, 400 | 401) && answer["error"] == "invalid_grant" {
        return Ok(Standing::Revoked);
    }
    tracing::info!(status, "an issuer answered a refresh with an error");

    Err(OidcError::Unreachable)
}

/// A request to the token endpoint, authenticated with client_secret_basic.
// NOTE: RFC 6749 section 2.3.1: the id and secret are form-encoded before they go into Basic.
fn token_request(token_endpoint: &str, client_id: &str, secret: &str) -> Result<PendingRequest, OidcError> {
    endpoint(token_endpoint)?;
    let encode = |value: &str| url::form_urlencoded::byte_serialize(value.as_bytes()).collect::<String>();

    Ok(fetch::CLIENT
        .post(token_endpoint)
        .basic_auth(encode(client_id), encode(secret)))
}

/// The claims of an ID token OpenCash reads, after its signature and claims were checked.
#[derive(Debug)]
pub struct IdToken {
    pub subject: String,
    /// The `amr` values (RFC 8176), empty when the issuer sends none.
    pub amr: Vec<String>,
    pub name: Option<String>,
    /// The `email` claim, which proves nothing unless `email_verified` (OIDC Core 1.0 section 5.1).
    pub email: Option<String>,
    pub email_verified: bool,
    /// Google's `hd` claim: the Workspace domain of the account, absent for a personal account.
    pub hosted_domain: Option<String>,
    /// Microsoft Entra ID's optional `xms_edov` claim: the tenant proved the domain of `email`.
    pub email_domain_verified: bool,
    /// When the issuer last signed the user in (`auth_time`), in seconds since the epoch.
    pub auth_time: Option<i64>,
}

/// What the ID token must have been issued for.
pub struct Expected<'a> {
    pub issuer: &'a str,
    pub client_id: &'a str,
    pub nonce: &'a str,
    pub algorithms: &'a [SigningAlg],
    pub now: i64,
    /// When the request that asked a re-authentication left, for a token that must prove one.
    pub reauthenticated_after: Option<i64>,
}

/// How far the issuer's clock may run ahead of OpenCash's, in seconds.
const SKEW: i64 = 60;

/// How old an ID token may be at the callback, in seconds.
const MAX_AGE: i64 = 600;

/// Verifies the ID token against the issuer's JWKS and checks its claims.
///
/// # Errors
///
/// Returns [`OidcError::Invalid`] naming the first check that failed, and
/// [`OidcError::Unreachable`] when the JWKS cannot be read.
// NOTE: OIDC Core 1.0 section 3.1.3.7: the signature with the issuer's key, `iss`, `aud`, `azp`, `exp`,
// `iat` and `nonce`; RFC 8725 section 3.1 for the algorithm.
pub async fn verify(jwks_uri: &str, id_token: &str, expected: &Expected<'_>) -> Result<IdToken, OidcError> {
    endpoint(jwks_uri)?;
    let jwks: jwt::Jwks = fetch::json(fetch::CLIENT.get(jwks_uri)).await?;
    let claims = jwt::verify(id_token, &jwks, expected.algorithms)?;

    claims_of(&claims, expected)
}

fn claims_of(claims: &Value, expected: &Expected<'_>) -> Result<IdToken, OidcError> {
    if claims["iss"] != expected.issuer {
        return Err(OidcError::Invalid("iss"));
    }
    let audiences: Vec<&str> = match &claims["aud"] {
        Value::String(audience) => vec![audience],
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if !audiences.contains(&expected.client_id) {
        return Err(OidcError::Invalid("aud"));
    }
    let azp = claims["azp"].as_str();
    if (audiences.len() > 1 || azp.is_some()) && azp != Some(expected.client_id) {
        return Err(OidcError::Invalid("azp"));
    }
    if !claims["exp"].as_i64().is_some_and(|exp| exp + SKEW > expected.now) {
        return Err(OidcError::Invalid("exp"));
    }
    if !claims["iat"]
        .as_i64()
        .is_some_and(|iat| iat <= expected.now + SKEW && iat >= expected.now - MAX_AGE)
    {
        return Err(OidcError::Invalid("iat"));
    }
    let nonce = claims["nonce"].as_str().unwrap_or_default();
    if !same(nonce.as_bytes(), expected.nonce.as_bytes()) {
        return Err(OidcError::Invalid("nonce"));
    }
    // NOTE: OIDC Core 1.0 section 3.1.2.1 (`max_age`) and section 3.1.3.7 item 13: after `max_age=0` the
    // token carries `auth_time`, and a sign-in from before the request proves no re-authentication.
    if let Some(after) = expected.reauthenticated_after
        && !claims["auth_time"]
            .as_i64()
            .is_some_and(|auth_time| auth_time >= after - SKEW && auth_time <= expected.now + SKEW)
    {
        return Err(OidcError::Invalid("auth_time"));
    }
    let subject = claims["sub"]
        .as_str()
        .filter(|sub| !sub.is_empty())
        .ok_or(OidcError::Invalid("sub"))?;

    Ok(IdToken {
        subject: subject.to_owned(),
        amr: claims["amr"]
            .as_array()
            .map(|amr| amr.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default(),
        name: claims["name"].as_str().map(str::to_owned),
        email: claims["email"].as_str().map(str::to_owned),
        email_verified: claims["email_verified"] == true,
        hosted_domain: claims["hd"].as_str().map(str::to_owned),
        email_domain_verified: claims["xms_edov"] == true,
        auth_time: claims["auth_time"].as_i64(),
    })
}

/// The userinfo claims OpenCash reads (OIDC Core 1.0 section 5.3.2).
#[derive(Debug)]
pub struct UserInfo {
    pub name: Option<String>,
    pub email: Option<String>,
    pub email_verified: bool,
    /// Congressus's `IBAN` claim of the `bank` scope (kennisbank 2637210).
    pub iban: Option<String>,
}

/// Reads the userinfo of the signed-in subject.
///
/// # Errors
///
/// Returns [`OidcError::Invalid`] when the userinfo names another subject, and
/// [`OidcError::Unreachable`] when it cannot be read.
// NOTE: OIDC Core 1.0 section 5.3.4: the `sub` of the userinfo must equal the ID token's.
pub async fn userinfo(userinfo_endpoint: &str, access_token: &str, subject: &str) -> Result<UserInfo, OidcError> {
    endpoint(userinfo_endpoint)?;
    let claims: Value = fetch::json(fetch::CLIENT.get(userinfo_endpoint).token(access_token)).await?;
    if claims["sub"] != subject {
        return Err(OidcError::Invalid("userinfo sub"));
    }

    Ok(UserInfo {
        name: claims["name"].as_str().map(str::to_owned),
        email: claims["email"].as_str().map(str::to_lowercase),
        email_verified: claims["email_verified"] == true,
        iban: claims["IBAN"].as_str().map(str::to_owned),
    })
}

/// Compares a value the browser returned with the one the session kept, in constant time.
pub fn same(returned: &[u8], kept: &[u8]) -> bool {
    aws_lc_rs::constant_time::verify_slices_are_equal(returned, kept).is_ok()
}

/// Tells whether the `amr` of a sign-in proves more than one factor or a key.
// NOTE: RFC 8176 section 2 and ASVS 5.0 6.8.4: `mfa`, `hwk` and `swk` count (owner, 2026-12-15);
// anything else, an absent `amr` included, is the lowest strength.
pub fn multi_factor(amr: &[String]) -> bool {
    amr.iter()
        .any(|method| matches!(method.as_str(), "mfa" | "hwk" | "swk"))
}

#[cfg(test)]
mod tests;
