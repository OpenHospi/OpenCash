// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The admin dashboard's sign-in through OpenHospi's own Google Workspace: OpenID Connect with the
//! authorization code flow, and the person's membership of the two admin groups asked with their
//! own token.
//!
//! The framework's social login checks `state`, PKCE and the ID token's `aud`, and waives the
//! signature (laravel-rust 0.4 `social-login.md`, "Reading profiles from the provider's API"); it
//! has no `nonce`, so this module runs the flow itself with every check of ARCHITECTURE 4.4.

use aws_lc_rs::constant_time::verify_slices_are_equal;
use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::http::client;
use laravel::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::config::admin::Workspace;
use crate::models::AdminRole;
use crate::outbound::{self, Answer, Unanswered};

// NOTE: Google's OpenID Connect discovery document (docs/specs/google-identity/): these endpoints,
// RS256 only, and `authorization_response_iss_parameter_supported` (RFC 9207).
const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const JWKS: &str = "https://www.googleapis.com/oauth2/v3/certs";
const ISSUER: &str = "https://accounts.google.com";
const SCOPES: &str = "openid email profile https://www.googleapis.com/auth/cloud-identity.groups.readonly";

// NOTE: Cloud Identity API v1, groups.lookup and groups.memberships.lookup: both work on every
// Workspace edition, where checkTransitiveMembership needs Enterprise or Cloud Identity Premium.
const GROUP_LOOKUP: &str = "https://cloudidentity.googleapis.com/v1/groups:lookup";
const MEMBERSHIP_LOOKUP: &str = "https://cloudidentity.googleapis.com/v1/groups/{group}/memberships:lookup";

/// How far the ID token's `iat` may lie ahead of this server's clock.
const CLOCK_SKEW: i64 = 60;
/// How long one call to Google may take, its answer whole.
const ANSWER_TIME: std::time::Duration = std::time::Duration::from_secs(10);
/// The most one answer of Google may hold; the largest, the JWKS, is a few kilobytes.
const MAX_BYTES: usize = 64 * 1024;

const PENDING: &str = "admin.sign_in";

/// Why a sign-in through Google did not give an admin.
#[derive(Debug, thiserror::Error)]
pub enum SignInError {
    /// The callback matches no sign-in this session started.
    #[error("the callback matches no sign-in of this session")]
    InvalidState,
    /// The person cancelled at Google.
    #[error("the sign-in was cancelled at Google")]
    Denied,
    /// Google could not be reached, or its answer passed the size or time cap.
    #[error("Google gave no answer OpenCash reads")]
    Unreachable(#[from] Unanswered),
    /// Google's answer failed a check; the reason names the check, never a value.
    #[error("Google's answer failed a check: {0}")]
    Untrusted(&'static str),
    /// Google refused the named call.
    #[error("Google refused the {0}: {1}")]
    Refused(&'static str, Refusal),
    /// Google did not give the person's groups, refused or unreadable.
    #[error("Google did not give the groups: {}", .0.as_ref().map_or_else(|| "an unreadable answer".to_owned(), Refusal::to_string))]
    GroupsUnread(Option<Refusal>),
    /// The account is outside the Workspace, its address is unverified, or it is in no admin group.
    #[error("the account is no admin")]
    NotAdmin,
}

/// What Google said when it refused a call: the HTTP status, Google's error reason, such as
/// `SERVICE_DISABLED` or `invalid_grant`, and its message with every e-mail address masked.
#[derive(Debug)]
pub struct Refusal {
    pub status: u16,
    pub reason: Option<String>,
    pub message: Option<String>,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "status {}, reason {}, message {}",
            self.status,
            self.reason.as_deref().unwrap_or("none"),
            self.message.as_deref().unwrap_or("none")
        )
    }
}

/// Why a call to Google gave no answer to read.
enum Failure {
    Refused(Refusal),
    Unreadable,
}

/// The sign-in a session started, kept until its callback.
#[derive(Serialize, Deserialize)]
struct Pending {
    state: String,
    nonce: String,
    verifier: String,
}

/// The query Google sends to the callback.
#[laravel::query]
pub struct Callback {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub iss: Option<String>,
}

/// A person of the OpenCash team, as Google confirmed them.
#[derive(Debug)]
pub struct Identity {
    pub sub: String,
    pub email: String,
    pub role: AdminRole,
}

/// Starts a sign-in in `session` and returns the address at Google to send the person to.
///
/// # Errors
///
/// Returns [`SignInError::Untrusted`] when the redirect address is no URL.
pub fn start(session: &Session, workspace: &Workspace<'_>, redirect: &str) -> Result<String, SignInError> {
    let pending = Pending {
        state: laravel::str::random(40),
        nonce: laravel::str::random(40),
        verifier: laravel::str::random(64),
    };
    // NOTE: RFC 7636 4.2: the S256 challenge is the base64url SHA-256 of the verifier.
    let challenge = URL_SAFE_NO_PAD.encode(digest(&SHA256, pending.verifier.as_bytes()));
    let mut url = Url::parse(AUTHORIZE).map_err(|_| SignInError::Untrusted("authorization endpoint"))?;
    url.query_pairs_mut()
        .append_pair("client_id", workspace.client_id)
        .append_pair("redirect_uri", redirect)
        .append_pair("response_type", "code")
        .append_pair("scope", SCOPES)
        .append_pair("state", &pending.state)
        .append_pair("nonce", &pending.nonce)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        // Google's account chooser offers only Workspace accounts; the callback checks `hd` anyway.
        .append_pair("hd", workspace.hd)
        .append_pair("prompt", "select_account");
    session.put(PENDING, pending);

    Ok(url.into())
}

/// Finishes the sign-in the session started: exchanges the code, verifies the ID token, and reads
/// the person's admin groups with their access token, which is then dropped.
///
/// # Errors
///
/// Returns a [`SignInError`] for every refusal; nothing is stored on any of them.
pub async fn finish(
    session: &Session,
    callback: &Callback,
    workspace: &Workspace<'_>,
    redirect: &str,
) -> Result<Identity, SignInError> {
    let pending: Option<Pending> = session.pull(PENDING);
    if callback.error.as_deref() == Some("access_denied") {
        return Err(SignInError::Denied);
    }
    let pending = pending
        .filter(|pending| {
            callback
                .state
                .as_deref()
                .is_some_and(|state| verify_slices_are_equal(state.as_bytes(), pending.state.as_bytes()).is_ok())
        })
        .ok_or(SignInError::InvalidState)?;
    // NOTE: RFC 9207 2.4: an `iss` in the authorization response must be the issuer's.
    if callback.iss.as_deref().is_some_and(|iss| iss != ISSUER) {
        return Err(SignInError::Untrusted("iss of the response"));
    }
    if callback.error.is_some() {
        return Err(SignInError::Untrusted("error at the authorization endpoint"));
    }
    let code = callback.code.as_deref().ok_or(SignInError::InvalidState)?;

    let tokens = client::post(TOKEN).form([
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect),
        ("client_id", workspace.client_id),
        ("client_secret", workspace.client_secret),
        ("code_verifier", &pending.verifier),
    ]);
    let tokens: Tokens = answer(&outbound::read(tokens, MAX_BYTES, ANSWER_TIME).await?, "token request")?;
    let keys: Keys = answer(
        &outbound::read(client::get(JWKS), MAX_BYTES, ANSWER_TIME).await?,
        "JWKS request",
    )?;
    let claims = verify(
        &tokens.id_token,
        &keys,
        workspace.client_id,
        &pending.nonce,
        laravel::now().timestamp().as_second(),
    )?;
    if claims.hd.as_deref() != Some(workspace.hd) || !claims.email_verified {
        return Err(SignInError::NotAdmin);
    }
    let role = role(&tokens.access_token, &claims.email, workspace).await?;

    Ok(Identity {
        sub: claims.sub,
        email: claims.email,
        role,
    })
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    id_token: String,
}

#[derive(Deserialize)]
struct Keys {
    keys: Vec<Key>,
}

#[derive(Deserialize)]
struct Key {
    kid: Option<String>,
    kty: String,
    alg: Option<String>,
    n: Option<String>,
    e: Option<String>,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: Option<String>,
}

/// The claims of a Google ID token that the sign-in reads.
#[derive(Deserialize)]
struct Claims {
    iss: String,
    aud: Value,
    azp: Option<String>,
    sub: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    email_verified: bool,
    hd: Option<String>,
    nonce: Option<String>,
    exp: i64,
    iat: i64,
}

/// Verifies a Google ID token against Google's keys and returns its claims.
///
/// # Errors
///
/// Returns [`SignInError::Untrusted`] naming the first check that fails.
// NOTE: OpenID Connect Core 1.0 3.1.3.7: the signature with a key of the issuer's JWKS, `iss`, `aud`
// (and `azp` with more than one audience), `exp`, `iat` and `nonce`; RS256 only, RSA keys of 2048
// bits or more (docs/ARCHITECTURE.md 4.4; RFC 7518 3.3).
fn verify(token: &str, keys: &Keys, client_id: &str, nonce: &str, now: i64) -> Result<Claims, SignInError> {
    let untrusted = SignInError::Untrusted;
    let mut parts = token.split('.');
    let (Some(header), Some(payload), Some(signature), None) = (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(untrusted("form of the ID token"));
    };
    let header: Header = decode(header).ok_or(untrusted("header of the ID token"))?;
    if header.alg != "RS256" {
        return Err(untrusted("algorithm of the ID token"));
    }
    let key = keys
        .keys
        .iter()
        .find(|key| key.kty == "RSA" && key.alg.as_deref().is_none_or(|alg| alg == "RS256") && key.kid == header.kid)
        .ok_or(untrusted("key of the ID token"))?;
    let n = key.n.as_deref().and_then(|n| URL_SAFE_NO_PAD.decode(n).ok());
    let e = key.e.as_deref().and_then(|e| URL_SAFE_NO_PAD.decode(e).ok());
    let (Some(n), Some(e)) = (n, e) else {
        return Err(untrusted("key of the ID token"));
    };
    let signature = URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(|_| untrusted("signature of the ID token"))?;
    let signed = token.rsplit_once('.').map_or(token, |(signed, _)| signed);
    RsaPublicKeyComponents { n: &n, e: &e }
        .verify(&RSA_PKCS1_2048_8192_SHA256, signed.as_bytes(), &signature)
        .map_err(|_| untrusted("signature of the ID token"))?;

    let claims: Claims = decode(payload).ok_or(untrusted("claims of the ID token"))?;
    if claims.iss != ISSUER && claims.iss != "accounts.google.com" {
        return Err(untrusted("iss of the ID token"));
    }
    let audiences: Vec<&str> = match &claims.aud {
        Value::String(audience) => vec![audience],
        Value::Array(audiences) => audiences.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if !audiences.contains(&client_id) || (audiences.len() > 1 && claims.azp.as_deref() != Some(client_id)) {
        return Err(untrusted("aud of the ID token"));
    }
    if claims.exp <= now {
        return Err(untrusted("exp of the ID token"));
    }
    if claims.iat > now + CLOCK_SKEW {
        return Err(untrusted("iat of the ID token"));
    }
    let same_nonce = claims
        .nonce
        .as_deref()
        .is_some_and(|claimed| verify_slices_are_equal(claimed.as_bytes(), nonce.as_bytes()).is_ok());
    if !same_nonce {
        return Err(untrusted("nonce of the ID token"));
    }
    if claims.sub.is_empty() {
        return Err(untrusted("sub of the ID token"));
    }

    Ok(claims)
}

fn decode<T: DeserializeOwned>(part: &str) -> Option<T> {
    URL_SAFE_NO_PAD
        .decode(part)
        .ok()
        .and_then(|json| serde_json::from_slice(&json).ok())
}

fn json<T: DeserializeOwned>(response: &Answer) -> Result<T, Failure> {
    if !response.successful() {
        return Err(Failure::Refused(refusal(response)));
    }
    response.json().map_err(|_| Failure::Unreadable)
}

/// Reads the answer to the token or JWKS request as [`json`] does, naming the call when it fails.
fn answer<T: DeserializeOwned>(response: &Answer, what: &'static str) -> Result<T, SignInError> {
    json(response).map_err(|failure| match failure {
        Failure::Refused(refusal) => SignInError::Refused(what, refusal),
        Failure::Unreadable => SignInError::Untrusted(what),
    })
}

/// The longest message of Google's kept in a refusal.
const MAX_MESSAGE: usize = 300;

/// Reads a refusal: Google's error reason is the `reason` of an `ErrorInfo` detail or the `status`
/// of a Google API error, or the `error` of an OAuth token error, and is kept only as an
/// upper-case or snake-case code. The message is the API error's `message` or the OAuth
/// `error_description`; Google may quote the request in it, so every word with an `@` is masked.
// NOTE: Google AIP-193 "Errors" (Status.message, ErrorInfo.reason, Status.status) and RFC 6749
// 5.2 (`error`, `error_description`).
fn refusal(response: &Answer) -> Refusal {
    let body: Value = response.json().unwrap_or_default();
    let error = body.get("error");
    let reason = match error {
        Some(Value::String(code)) => Some(code.as_str()),
        Some(error @ Value::Object(_)) => error
            .get("details")
            .and_then(Value::as_array)
            .and_then(|details| details.iter().find_map(|detail| detail.get("reason")?.as_str()))
            .or_else(|| error.get("status")?.as_str()),
        _ => None,
    }
    .filter(|reason| reason.len() <= 64 && reason.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'));
    let message = error
        .and_then(|error| error.get("message"))
        .or_else(|| body.get("error_description"))
        .and_then(Value::as_str)
        .map(masked)
        .filter(|message| !message.is_empty());

    Refusal {
        status: response.status.as_u16(),
        reason: reason.map(str::to_owned),
        message,
    }
}

/// Google's message on one line, at most [`MAX_MESSAGE`] characters, with every word that holds
/// an `@` replaced by `<e-mail>`.
fn masked(message: &str) -> String {
    let mut line = String::new();
    for word in message.split_whitespace() {
        let word: String = if word.contains('@') {
            "<e-mail>".to_owned()
        } else {
            word.chars().filter(|c| !c.is_control()).collect()
        };
        if line.chars().count() + word.chars().count() + 1 > MAX_MESSAGE {
            break;
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&word);
    }
    line
}

/// The answer to `groups:lookup`: the group's resource name, `groups/{id}`.
#[derive(Deserialize)]
struct Group {
    name: String,
}

/// Asks Google, with the person's own token, whether they are a direct member of the bestuur
/// group and then of the support group, and returns the role of the first group that has them.
// NOTE: searchDirectGroups answers 400 INVALID_ARGUMENT to a non-admin caller in OpenHospi's
// Workspace with every label; groups.lookup and memberships.lookup answer it. A group hides its
// members from a non-admin unless its "Who can view members" includes Group Members.
async fn role(access_token: &str, email: &str, workspace: &Workspace<'_>) -> Result<AdminRole, SignInError> {
    for (group, role) in [
        (workspace.bestuur_group, AdminRole::Bestuur),
        (workspace.support_group, AdminRole::Support),
    ] {
        if is_member(access_token, email, group).await? {
            return Ok(role);
        }
    }

    Err(SignInError::NotAdmin)
}

/// Whether the person is a direct member of the group with this address: the membership lookup
/// answers 200 for a member and 404 for anyone else; every other answer is an error.
async fn is_member(access_token: &str, email: &str, group: &str) -> Result<bool, SignInError> {
    let found = client::get(GROUP_LOOKUP)
        .token(access_token)
        .query([("groupKey.id", group)]);
    let found = outbound::read(found, MAX_BYTES, ANSWER_TIME).await?;
    let Group { name } = json(&found).map_err(groups_unread)?;
    let id = name
        .strip_prefix("groups/")
        .filter(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        .ok_or(SignInError::GroupsUnread(None))?;
    let membership = client::get(MEMBERSHIP_LOOKUP)
        .url_parameters([("group", id)])
        .token(access_token)
        .query([("memberKey.id", email)]);
    let membership = outbound::read(membership, MAX_BYTES, ANSWER_TIME).await?;
    if membership.status.as_u16() == 404 {
        return Ok(false);
    }
    json::<Value>(&membership).map_err(groups_unread)?;

    Ok(true)
}

fn groups_unread(failure: Failure) -> SignInError {
    SignInError::GroupsUnread(match failure {
        Failure::Refused(refusal) => Some(refusal),
        Failure::Unreadable => None,
    })
}
