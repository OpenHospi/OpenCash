// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The authorization endpoint of OpenCash for MCP clients: the consent page and the user's answer.

use laravel::auth::{Authenticated, Authorizable};
use laravel::container::Inject;
use laravel::http::RequestId;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::{SignedDuration, Timestamp};
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use url::Url;
use webauthn_rs::prelude::{PasskeyAuthentication, PublicKeyCredential, RequestChallengeResponse, Webauthn};

use crate::http::handlers::account_passkeys::{refusal, refused};
use crate::http::handlers::issuer_sign_in;
use crate::http::handlers::passkey_sign_in::answer;
use crate::http::middleware::SignedIn;
use crate::mcp::client::{ClientError, McpClient, host_of};
use crate::mcp::{self, Scope, Scopes};
use crate::models::CHALLENGE_LIFETIME;
use crate::models::{Issuer, IssuerGrant, LedgerPolicy, McpGrant, Passkey, User, Vereniging, switched_on};

/// How long after signing in a user may approve a client without signing in afresh.
// NOTE: docs/research/mcp-server.md 4.3 (5 to 15 minutes); ASVS 5.0 7.5.3: a sensitive change asks
// a recent authentication.
const RECENT: SignedDuration = SignedDuration::from_mins(10);

const CEREMONY: &str = "oauth_consent";

/// The session key of the consent page the issuer's sign-in again goes back to.
const BACK: &str = "oauth_consent_back";

/// The challenge of the fresh passkey sign-in the consent page shows.
#[derive(Serialize, Deserialize)]
struct Ceremony {
    confirm: PasskeyAuthentication,
    issued: Timestamp,
}

/// The answer to the page's passkey challenge, as `PublicKeyCredential.toJSON()` gives it.
#[derive(Deserialize)]
struct Fresh {
    confirmation: Option<PublicKeyCredential>,
}

/// The parameters of an authorization request.
#[laravel::query]
pub struct AuthorizationRequest {
    response_type: Option<String>,
    response_mode: Option<String>,
    client_id: Option<String>,
    redirect_uri: Option<String>,
    scope: Option<String>,
    state: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
    resource: Option<String>,
}

/// The user's answer on the consent page.
#[laravel::input]
pub struct Answer {
    #[serde(default)]
    approve: bool,
}

/// Why the consent page offers nothing: the switch is off, or the client or its redirect URI is
/// not known, so no answer may go back to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Problem {
    Off,
    Client,
    Unreachable,
    Redirect,
}

impl Problem {
    const fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Client => "client",
            Self::Unreachable => "unreachable",
            Self::Redirect => "redirect",
        }
    }

    const fn status(self) -> u16 {
        match self {
            Self::Off => 200,
            Self::Client | Self::Redirect => 400,
            Self::Unreachable => 503,
        }
    }
}

/// A request that may be answered on its redirect URI.
struct Checked {
    client: McpClient,
    redirect_uri: String,
    code_challenge: String,
    scopes: Scopes,
}

/// What a request ends in before the user answers.
enum Outcome {
    /// The page shows the problem and offers nothing.
    Problem(Problem),
    /// The browser goes back to the client with an error.
    Back(String),
}

/// Shows the consent page: the client, its host, where it sends the answer, the vereniging, the
/// scopes in words and how long the connection lasts.
// NOTE: ASVS 5.0 10.7.1 and 10.7.2; draft-ietf-oauth-v2-1-13 4.1.1 and 4.1.2.1.
pub async fn show(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    Query(request): Query<AuthorizationRequest>,
    session: Session,
    page: Request,
) -> laravel::Result<Response> {
    let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
    let checked = match check(&request, &user).await? {
        Ok(checked) => checked,
        Err(Outcome::Back(location)) => return Ok(inertia::location(location)?.into_response()),
        Err(Outcome::Problem(problem)) => return Ok(problem_page(problem, &vereniging.name).into_response()),
    };
    let (confirm, sign_in_again) = start_afresh(&webauthn, &user, &session, &page).await?;
    let scopes: Vec<&str> = checked.scopes.iter().map(Scope::name).collect();
    let host = checked.client.host();
    let local_only = checked.client.local_only();

    Ok(inertia::render(
        "Auth/OAuthConsent",
        props! {
            problem => None::<&str>,
            vereniging => vereniging.name,
            client => props! { name => checked.client.name, host => host },
            redirectHost => host_of(&checked.redirect_uri),
            localOnly => local_only,
            scopes => scopes,
            confirm => confirm,
            signInAgain => sign_in_again,
        },
    )
    .into_response())
}

/// Takes the user's answer and sends the browser back to the client: with a code bound to this
/// request when the user approved, with `access_denied` otherwise.
// NOTE: draft-ietf-oauth-v2-1-13 4.1.2 and 4.1.2.1; RFC 9207 section 2 (`iss` in every answer).
pub async fn store(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    Query(request): Query<AuthorizationRequest>,
    session: Session,
    request_id: RequestId,
    body: Request,
) -> laravel::Result<Response> {
    let reply = body.parse::<Answer>()?;
    let checked = match check(&request, &user).await? {
        Ok(checked) => checked,
        Err(Outcome::Back(location)) => return Ok(inertia::location(location)?.into_response()),
        Err(Outcome::Problem(problem)) => {
            let vereniging = Vereniging::find_or_fail(user.vereniging_id).await?;
            return Ok(problem_page(problem, &vereniging.name).into_response());
        }
    };
    let state = request.state.as_deref();
    let location = if reply.approve {
        if !SignedIn::recent(&session, RECENT) || offline_due(&user).await? {
            signed_in_afresh(&webauthn, &user, &session, &request_id, &body).await?;
        }
        let code = McpGrant::start(
            &user,
            &checked.client,
            &checked.redirect_uri,
            &checked.code_challenge,
            checked.scopes,
            &request_id.to_string(),
        )
        .await?;
        back(&checked.redirect_uri, &[("code", Some(&code)), ("state", state)])?
    } else {
        back(
            &checked.redirect_uri,
            &[("error", Some("access_denied")), ("state", state)],
        )?
    };

    Ok(inertia::location(location)?.into_response())
}

/// Starts the fresh sign-in a session signed in longer than [`RECENT`] ago gives before it approves,
/// or one whose Google refresh token is due ([`offline_due`]): returns the passkey challenge, or for a
/// user without a passkey whether they sign in again at the vereniging's issuer first.
async fn start_afresh(
    webauthn: &Webauthn,
    user: &User,
    session: &Session,
    page: &Request,
) -> laravel::Result<(Option<RequestChallengeResponse>, bool)> {
    if SignedIn::recent(session, RECENT) && !offline_due(user).await? {
        return Ok((None, false));
    }
    let held: Vec<_> = Passkey::of(user)
        .await?
        .into_iter()
        .map(|(_, credential)| credential)
        .collect();
    if !held.is_empty() {
        let (options, confirm) = Passkey::start_confirming(webauthn, &held)?;
        session.put(
            CEREMONY,
            Ceremony {
                confirm,
                issued: laravel::now().timestamp(),
            },
        );
        return Ok((Some(options), false));
    }
    if user.issuer_subject_index.is_none() || issuer_sign_in::holds_mcp_reauthentication(session, user.id) {
        return Ok((None, false));
    }
    if let Some(page) = page.uri().path_and_query() {
        session.put(BACK, page.as_str());
    }

    Ok((None, true))
}

/// Checks the fresh sign-in [`start_afresh`] asked: the answer to the page's passkey challenge, or
/// for a user without a passkey a sign-in again at the issuer that this consent asked.
async fn signed_in_afresh(
    webauthn: &Webauthn,
    user: &User,
    session: &Session,
    request_id: &RequestId,
    body: &Request,
) -> laravel::Result<()> {
    if Passkey::of(user).await?.is_empty() {
        if issuer_sign_in::mcp_reauthenticated(session, user.id) {
            return Ok(());
        }
        tracing::info!(
            user = %user.id,
            vereniging = %user.vereniging_id,
            request = %request_id,
            "a consent without a fresh issuer sign-in was refused"
        );
        invalid!(credential => "issuerAgain");
    }
    let ceremony = session
        .pull::<Ceremony>(CEREMONY)
        .filter(|ceremony| laravel::now().timestamp().duration_since(ceremony.issued) < CHALLENGE_LIFETIME);
    let confirmation = answer::<Fresh>(body).and_then(|fresh| fresh.confirmation);
    let (Some(confirmation), Some(ceremony)) = (confirmation, ceremony) else {
        return refused(user, request_id).map(drop);
    };
    if let Err(error) = Passkey::confirm(webauthn, user, &confirmation, &ceremony.confirm).await {
        return refusal(error, user, request_id).map(drop);
    }

    Ok(())
}

/// Whether a user who signs in only at a Google issuer must sign in there again for this consent,
/// however recent their sign-in: while no kept refresh token confirms them, since only that sign-in
/// asks Google for one.
// NOTE: ASVS 5.0 7.4.2 (docs/ARCHITECTURE.md 4.15): without the refresh token the grant ends with
// the session time, because OpenCash never learns that Google disabled the user.
async fn offline_due(user: &User) -> laravel::Result<bool> {
    if user.issuer_subject_index.is_none()
        || Passkey::query().filter(Passkey::user_id.eq(user.id)).exists().await?
        || IssuerGrant::confirms(user.vereniging_id, user.id, laravel::now().timestamp()).await?
    {
        return Ok(false);
    }

    Ok(Issuer::of(user.vereniging_id)
        .await?
        .is_some_and(|issuer| issuer.google()))
}

/// Returns the browser to the consent page that sent it to sign in again at the issuer.
pub(crate) fn back_to_consent(session: &Session) -> Redirect {
    let page = session
        .pull::<String>(BACK)
        .filter(|page| page.starts_with("/oauth/authorize?"));
    Redirect::to(page.unwrap_or_else(|| "/home".to_owned()))
}

fn problem_page(problem: Problem, vereniging: &str) -> inertia::Page {
    inertia::render(
        "Auth/OAuthConsent",
        props! { problem => problem.name(), vereniging => vereniging },
    )
    .with_status(problem.status())
}

/// Checks an authorization request in the order the answer to it must take: first whether an
/// answer may go to its redirect URI at all, then the rest, whose errors go back there.
async fn check(request: &AuthorizationRequest, user: &User) -> laravel::Result<Result<Checked, Outcome>> {
    if !switched_on(user.vereniging_id).await? {
        return Ok(Err(Outcome::Problem(Problem::Off)));
    }
    let Some(client_id) = request.client_id.as_deref() else {
        return Ok(Err(Outcome::Problem(Problem::Client)));
    };
    let client = match McpClient::find(client_id).await {
        Ok(client) => client,
        Err(error) => {
            return match error.downcast_ref::<ClientError>() {
                Some(ClientError::Unreachable) => Ok(Err(Outcome::Problem(Problem::Unreachable))),
                Some(ClientError::NotAnIdentifier | ClientError::Invalid) => Ok(Err(Outcome::Problem(Problem::Client))),
                None => Err(error),
            };
        }
    };
    // NOTE: draft-ietf-oauth-v2-1-13 4.1.1: without `redirect_uri` the client's only one applies.
    let redirect_uri = match request.redirect_uri.as_deref() {
        Some(uri) => client.redirect(uri).map(|_| uri.to_owned()),
        None => match client.redirect_uris.as_slice() {
            [only] => Some(only.clone()),
            _ => None,
        },
    };
    let Some(redirect_uri) = redirect_uri else {
        return Ok(Err(Outcome::Problem(Problem::Redirect)));
    };
    let refuse = |error: &str| -> laravel::Result<Result<Checked, Outcome>> {
        let location = back(
            &redirect_uri,
            &[("error", Some(error)), ("state", request.state.as_deref())],
        )?;
        Ok(Err(Outcome::Back(location)))
    };
    match request.response_type.as_deref() {
        Some("code") => {}
        Some(_) => return refuse("unsupported_response_type"),
        None => return refuse("invalid_request"),
    }
    // NOTE: ASVS 5.0 10.4.6 (a challenge is required and `plain` refused) and 10.4.12 (only the
    // query response mode); RFC 7636 4.2 (an S256 challenge is 43 base64url characters).
    let challenge = request.code_challenge.as_deref().filter(|challenge| {
        challenge.len() == 43
            && challenge
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    });
    let Some(code_challenge) = challenge else {
        return refuse("invalid_request");
    };
    if request.code_challenge_method.as_deref() != Some("S256")
        || request.response_mode.as_deref().is_some_and(|mode| mode != "query")
    {
        return refuse("invalid_request");
    }
    // NOTE: RFC 8707 section 2; MCP 2026-07-28 `basic/authorization/index.mdx`, "Resource Parameter
    // Implementation": clients must send it, and only the MCP server is a resource here.
    if request.resource.as_deref() != Some(mcp::resource().as_str()) {
        return refuse("invalid_target");
    }
    let asked = match request.scope.as_deref() {
        None => Some(Scopes::DEFAULT),
        Some(scope) => Scopes::parse(scope),
    };
    let Some(asked) = asked else {
        return refuse("invalid_scope");
    };
    let scopes = within_rights(asked, user).await?;
    if scopes.is_empty() {
        return refuse("invalid_scope");
    }

    Ok(Ok(Checked {
        client,
        redirect_uri,
        code_challenge: code_challenge.to_owned(),
        scopes,
    }))
}

/// Returns the scopes of `asked` that the user's role holds now: every member submits own
/// declaraties, every role reads and a role that books writes.
// NOTE: owner, 2026-12-20 (#1135, decision 2): each role connects within its own rights; ASVS 5.0
// 10.4.11 (only the scopes the client needs and the user holds).
async fn within_rights(asked: Scopes, user: &User) -> laravel::Result<Scopes> {
    let mut scopes = asked;
    if !user.can(LedgerPolicy::view, ()).await? {
        scopes = scopes.without(Scope::BoekhoudingLezen);
    }
    if !user.can(LedgerPolicy::book, ()).await? {
        scopes = scopes.without(Scope::BoekhoudingSchrijven);
    }
    Ok(scopes)
}

/// Returns the redirect URI with the answer's parameters and the issuer added to its query.
fn back(redirect_uri: &str, pairs: &[(&str, Option<&str>)]) -> laravel::Result<String> {
    let mut url = Url::parse(redirect_uri).ok().or_abort(400)?;
    {
        let mut query = url.query_pairs_mut();
        for (name, value) in pairs {
            if let Some(value) = value {
                query.append_pair(name, value);
            }
        }
        query.append_pair("iss", &mcp::issuer());
    }
    Ok(url.into())
}
