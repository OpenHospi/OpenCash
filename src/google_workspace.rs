// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The admin dashboard's sign-in through OpenHospi's own Google Workspace: the OpenID Connect flow
//! of [`crate::oidc`] with Google's fixed endpoints, and the person's membership of the two admin
//! groups asked with their own token.

use std::time::Duration;

use laravel::http::client;
use laravel::prelude::*;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

use crate::config::admin::Workspace;
use crate::models::AdminRole;
use crate::oidc::{self, Binding, Client, Expected, OidcError, SigningAlg};
use crate::outbound::{self, Answer, Unanswered};

// NOTE: Google's OpenID Connect discovery document (docs/specs/google-identity/): these endpoints,
// RS256 only, and `authorization_response_iss_parameter_supported` (RFC 9207).
const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const JWKS: &str = "https://www.googleapis.com/oauth2/v3/certs";
const ISSUER: &str = "https://accounts.google.com";
const ALGORITHMS: &[SigningAlg] = &[SigningAlg::RS256];
const SCOPES: &str = "openid email profile https://www.googleapis.com/auth/cloud-identity.groups.readonly";

// NOTE: Cloud Identity API v1, groups.lookup and groups.memberships.lookup: both work on every
// Workspace edition, where checkTransitiveMembership needs Enterprise or Cloud Identity Premium.
const GROUP_LOOKUP: &str = "https://cloudidentity.googleapis.com/v1/groups:lookup";
const MEMBERSHIP_LOOKUP: &str = "https://cloudidentity.googleapis.com/v1/groups/{group}/memberships:lookup";

/// The most a Cloud Identity answer may hold; a group or a membership is a few hundred bytes.
const MAX_BYTES: usize = 64 * 1024;
/// The longest a Cloud Identity answer may take to arrive whole.
const ANSWER_TIME: Duration = Duration::from_secs(10);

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
    /// Google could not be reached.
    #[error("Google could not be reached")]
    Unreachable,
    /// Google refused the sign-in, or its answer failed a check; the reason names the check, never
    /// a value.
    #[error("Google's answer was refused: {0}")]
    Refused(OidcError),
    /// Google did not give the person's groups, refused or unreadable.
    #[error("Google did not give the groups: {}", .0.as_ref().map_or_else(|| "an unreadable answer".to_owned(), Refusal::to_string))]
    GroupsUnread(Option<Refusal>),
    /// The account is outside the Workspace, its address is unverified, or it is in no admin group.
    #[error("the account is no admin")]
    NotAdmin,
}

impl From<OidcError> for SignInError {
    fn from(error: OidcError) -> Self {
        match error {
            OidcError::Unreachable => Self::Unreachable,
            refused => Self::Refused(refused),
        }
    }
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
/// Returns [`SignInError::Refused`] when the authorization address is no URL.
pub fn start(session: &Session, workspace: &Workspace<'_>, redirect: &str) -> Result<String, SignInError> {
    let binding = Binding::new();
    let client = Client {
        id: workspace.client_id,
        redirect_uri: redirect,
    };
    let mut url = Url::parse(&oidc::authorization_url(
        AUTHORIZE, &client, SCOPES, &binding, false, false,
    )?)
    .map_err(|_| OidcError::UnsafeUrl)?;
    // Google's account chooser offers only Workspace accounts; the callback checks `hd` anyway.
    url.query_pairs_mut()
        .append_pair("hd", workspace.hd)
        .append_pair("prompt", "select_account");
    session.put(PENDING, binding);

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
    let binding: Option<Binding> = session.pull(PENDING);
    if callback.error.as_deref() == Some("access_denied") {
        return Err(SignInError::Denied);
    }
    let binding = binding
        .filter(|binding| {
            callback
                .state
                .as_deref()
                .is_some_and(|state| oidc::same(state.as_bytes(), binding.state.as_bytes()))
        })
        .ok_or(SignInError::InvalidState)?;
    // NOTE: RFC 9207 section 2.4: an `iss` in the authorization response must be the issuer's.
    if callback.iss.as_deref().is_some_and(|iss| iss != ISSUER) {
        return Err(OidcError::Invalid("iss parameter").into());
    }
    if callback.error.is_some() {
        return Err(OidcError::Refused.into());
    }
    let code = callback.code.as_deref().ok_or(SignInError::InvalidState)?;

    let client = Client {
        id: workspace.client_id,
        redirect_uri: redirect,
    };
    let tokens = oidc::exchange(TOKEN, &client, workspace.client_secret, code, &binding.verifier).await?;
    // NOTE: OIDC Core 1.0 section 3.1.3.7: the `iss` claim exactly matches the issuer of Google's
    // discovery document, `azp` is checked whenever present, and `iat` is bounded on both sides.
    let expected = Expected {
        issuer: ISSUER,
        client_id: workspace.client_id,
        nonce: &binding.nonce,
        algorithms: ALGORITHMS,
        now: laravel::now().timestamp().as_second(),
        reauthenticated_after: None,
    };
    let token = oidc::verify(JWKS, &tokens.id_token, &expected).await?;
    let email = token
        .email
        .filter(|_| token.email_verified && token.hosted_domain.as_deref() == Some(workspace.hd))
        .ok_or(SignInError::NotAdmin)?;
    let role = role(&tokens.access_token, &email, workspace).await?;

    Ok(Identity {
        sub: token.subject,
        email,
        role,
    })
}

fn json<T: DeserializeOwned>(answer: &Answer) -> Result<T, Failure> {
    if !answer.successful() {
        return Err(Failure::Refused(refusal(answer)));
    }
    answer.json().map_err(|_| Failure::Unreadable)
}

/// The longest message of Google's kept in a refusal.
const MAX_MESSAGE: usize = 300;

/// Reads a refusal: Google's error reason is the `reason` of an `ErrorInfo` detail or the `status`
/// of a Google API error, or the `error` of an OAuth token error, and is kept only as an
/// upper-case or snake-case code. The message is the API error's `message` or the OAuth
/// `error_description`; Google may quote the request in it, so every word with an `@` is masked.
// NOTE: Google AIP-193 "Errors" (Status.message, ErrorInfo.reason, Status.status) and RFC 6749
// 5.2 (`error`, `error_description`).
fn refusal(answer: &Answer) -> Refusal {
    let body: Value = answer.json().unwrap_or_default();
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
        status: answer.status.as_u16(),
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
    let found = read(
        client::get(GROUP_LOOKUP)
            .token(access_token)
            .query([("groupKey.id", group)]),
    )
    .await?;
    let Group { name } = json(&found).map_err(groups_unread)?;
    let id = name
        .strip_prefix("groups/")
        .filter(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        .ok_or(SignInError::GroupsUnread(None))?;
    let membership = read(
        client::get(MEMBERSHIP_LOOKUP)
            .url_parameters([("group", id)])
            .token(access_token)
            .query([("memberKey.id", email)]),
    )
    .await?;
    if membership.status.as_u16() == 404 {
        return Ok(false);
    }
    json::<Value>(&membership).map_err(groups_unread)?;

    Ok(true)
}

/// Reads a Cloud Identity answer within [`MAX_BYTES`] and [`ANSWER_TIME`]; a longer one is unread.
async fn read(request: client::PendingRequest) -> Result<Answer, SignInError> {
    outbound::read(request, MAX_BYTES, ANSWER_TIME)
        .await
        .map_err(|unanswered| match unanswered {
            Unanswered::TooLarge(_) => SignInError::GroupsUnread(None),
            Unanswered::Unreachable(_) | Unanswered::Slow(_) => SignInError::Unreachable,
        })
}

fn groups_unread(failure: Failure) -> SignInError {
    SignInError::GroupsUnread(match failure {
        Failure::Refused(refusal) => Some(refusal),
        Failure::Unreadable => None,
    })
}
