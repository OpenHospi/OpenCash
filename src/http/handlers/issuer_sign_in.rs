// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::http::RequestId;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::prelude::*;
use laravel::time::{SignedDuration, Timestamp};
use laravel::url;
use serde::{Deserialize, Serialize};

use crate::http::handlers::issuer_reauthentications::{self, Back};
use crate::http::handlers::{
    account_passkeys, account_sessions, home, oauth_authorizations, profiles, second_factor, sign_in, sign_in_settings,
    sign_in_verenigingen,
};
use crate::http::middleware::SignedIn;
use crate::models::{
    AuditAction, AuditRecord, DEVICE_COOKIE, InvitationError, Invited, Issuer, IssuerError, IssuerGrant, IssuerKind,
    KnownDevice, Notice, Passkey, SecondFactor, User, UserId, VerenigingId,
};
use crate::oidc::{self, Binding, Client, Expected, IdToken, OidcError, Tokens};

const PENDING: &str = "issuer_sign_in";

const REAUTHENTICATED: &str = "issuer_reauthenticated";

// NOTE: OIDC Core 1.0 section 3.1.2.1 (`max_age`) and the decision on #902: the issuer's sign-in
// counts for 5 minutes after its `auth_time`.
pub(crate) const FRESH: SignedDuration = SignedDuration::from_mins(5);

/// A sign-in that waits for the issuer's answer: the vereniging, what the request bound, the
/// invitation it accepts, for a re-authentication who asked it, and whether a signed-in user
/// switches to the vereniging.
#[derive(Serialize, Deserialize)]
struct Pending {
    vereniging: VerenigingId,
    binding: Binding,
    invitation: Option<Invited>,
    reauthentication: Option<Asked>,
    #[serde(default)]
    switching: bool,
}

/// A re-authentication a signed-in user asked, when its request left, and whether its answer links
/// the issuer's account to the user.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Asked {
    user: UserId,
    at: i64,
    link: bool,
    /// The penningmeester tests the issuer from the settings, which the answer goes back to.
    #[serde(default)]
    settings: bool,
    /// The user lets an MCP client act for them, whose grant the issuer's refresh token keeps.
    #[serde(default)]
    mcp: bool,
    /// The user adds a first passkey while the issuer's word decides their access, which the
    /// issuer's refresh token keeps asking.
    #[serde(default)]
    passkey: bool,
}

impl Asked {
    /// Whether the answer's refresh token is kept, for which Google is asked `access_type=offline`.
    fn offline(self) -> bool {
        self.mcp || self.passkey
    }
}

/// A re-authentication the issuer proved, kept in the session until a change uses it; `at` is the
/// token's `auth_time`, and `mcp` tells that an MCP consent asked it.
#[derive(Serialize, Deserialize)]
struct Reauthenticated {
    user: UserId,
    at: Timestamp,
    #[serde(default)]
    mcp: bool,
}

/// Sends the browser to the vereniging's issuer, or returns `None` when it has none that a sign-in
/// confirmed. An address at a verified domain (`by_domain`) never goes to a Congressus issuer, whose
/// members sign in with their own accounts at any address.
///
/// # Errors
///
/// Returns the database's error, and an [`OidcError`] when the stored endpoint no longer parses.
pub(crate) async fn leave(
    vereniging: VerenigingId,
    by_domain: bool,
    session: &Session,
    inertia: &Inertia,
) -> laravel::Result<Option<HttpResponse>> {
    let Some(issuer) = vereniging
        .scope(async || Issuer::of(vereniging).await)
        .await?
        .filter(|issuer| issuer.confirmed_at.is_some() && !(by_domain && issuer.kind == IssuerKind::Congressus))
    else {
        return Ok(None);
    };

    send(&issuer, None, None, false, session, inertia).map(Some)
}

/// Sends a signed-in user to the issuer of another vereniging, whose answer signs them in there as
/// that vereniging's own account, or returns `None` when it has no issuer.
///
/// # Errors
///
/// Returns the database's error, and an [`OidcError`] when the stored endpoint no longer parses.
pub(crate) async fn switch(
    vereniging: VerenigingId,
    session: &Session,
    inertia: &Inertia,
) -> laravel::Result<Option<HttpResponse>> {
    let Some(issuer) = vereniging.scope(async || Issuer::of(vereniging).await).await? else {
        return Ok(None);
    };

    send(&issuer, None, None, true, session, inertia).map(Some)
}

/// Sends the browser of an open invitation to the vereniging's issuer, whose account the answer
/// links to the invited user, or returns `None` when the vereniging has no issuer.
///
/// # Errors
///
/// Returns the database's error, and an [`OidcError`] when the stored endpoint no longer parses.
pub(crate) async fn accept(
    vereniging: VerenigingId,
    invited: Invited,
    session: &Session,
    inertia: &Inertia,
) -> laravel::Result<Option<HttpResponse>> {
    let Some(issuer) = Issuer::of(vereniging).await? else {
        return Ok(None);
    };

    send(&issuer, Some(invited), None, false, session, inertia).map(Some)
}

/// Sends the signed-in user to their issuer to sign in again (ASVS 5.0 7.5.1), for an MCP consent
/// (`mcp`) asking the refresh token that keeps its grant, and for a first passkey of a user the
/// issuer's word decides ([`User::bound_to_issuer`]) the refresh token that keeps asking it, or
/// returns `None` when the vereniging has no issuer or the user does not sign in through it.
///
/// # Errors
///
/// Returns the database's error, and an [`OidcError`] when the stored endpoint no longer parses.
pub(crate) async fn reauthenticate(
    user: &User,
    settings: bool,
    mcp: bool,
    first_passkey: bool,
    session: &Session,
    inertia: &Inertia,
) -> laravel::Result<Option<HttpResponse>> {
    let Some(issuer) = Issuer::of(user.vereniging_id).await? else {
        return Ok(None);
    };
    if user.issuer_subject_index.is_none() {
        return Ok(None);
    }
    let asked = Asked {
        user: user.id,
        at: laravel::now().timestamp().as_second(),
        link: false,
        settings,
        mcp,
        passkey: first_passkey && user.bound_to_issuer().await?,
    };

    send(&issuer, None, Some(asked), false, session, inertia).map(Some)
}

/// Sends the signed-in user to sign in afresh at the vereniging's issuer, whose answer links the
/// issuer's account to the user, or returns `None` when the vereniging has no issuer or the user
/// has an issuer account already.
///
/// # Errors
///
/// Returns the database's error, and an [`OidcError`] when the stored endpoint no longer parses.
pub(crate) async fn link(
    user: &User,
    settings: bool,
    session: &Session,
    inertia: &Inertia,
) -> laravel::Result<Option<HttpResponse>> {
    let Some(issuer) = Issuer::of(user.vereniging_id).await? else {
        return Ok(None);
    };
    if user.issuer_subject_index.is_some() {
        return Ok(None);
    }
    let asked = Asked {
        user: user.id,
        at: laravel::now().timestamp().as_second(),
        link: true,
        settings,
        mcp: false,
        passkey: false,
    };

    send(&issuer, None, Some(asked), false, session, inertia).map(Some)
}

/// Tells whether the session holds a re-authentication of `user` through the issuer from the last
/// `within`, and uses it up.
pub(crate) fn reauthenticated(session: &Session, user: UserId, within: SignedDuration) -> bool {
    Reauthenticated::holds(session.pull(REAUTHENTICATED), user, within)
}

/// Tells whether the session holds a re-authentication of `user` that a change may still use.
pub(crate) fn holds_reauthentication(session: &Session, user: UserId, within: SignedDuration) -> bool {
    Reauthenticated::holds(session.get(REAUTHENTICATED), user, within)
}

/// Tells whether the session holds a re-authentication of `user` that an MCP consent asked within
/// [`FRESH`], which only an MCP consent uses.
pub(crate) fn holds_mcp_reauthentication(session: &Session, user: UserId) -> bool {
    Reauthenticated::holds(
        session
            .get::<Reauthenticated>(REAUTHENTICATED)
            .filter(|proof| proof.mcp),
        user,
        FRESH,
    )
}

/// Tells whether the session holds a re-authentication of `user` that an MCP consent asked within
/// [`FRESH`], and uses it up.
pub(crate) fn mcp_reauthenticated(session: &Session, user: UserId) -> bool {
    let held = holds_mcp_reauthentication(session, user);
    if held {
        session.forget(REAUTHENTICATED);
    }
    held
}

impl Reauthenticated {
    fn holds(proof: Option<Self>, user: UserId, within: SignedDuration) -> bool {
        proof.is_some_and(|proof| proof.user == user && laravel::now().timestamp().duration_since(proof.at) < within)
    }
}

fn send(
    issuer: &Issuer,
    invitation: Option<Invited>,
    asked: Option<Asked>,
    switching: bool,
    session: &Session,
    inertia: &Inertia,
) -> laravel::Result<HttpResponse> {
    let binding = Binding::new();
    let redirect_uri = url::route(show, ())?;
    let client = Client {
        id: &issuer.client_id,
        redirect_uri: &redirect_uri,
    };
    let location = oidc::authorization_url(
        &issuer.authorization_endpoint,
        &client,
        issuer.scopes(),
        &binding,
        asked.is_some(),
        issuer.google() && asked.is_some_and(Asked::offline),
    )?;
    session.put(
        PENDING,
        Pending {
            vereniging: issuer.vereniging_id,
            binding,
            invitation,
            reauthentication: asked,
            switching,
        },
    );

    Ok(inertia.location(location))
}

/// The issuer's authorization response (RFC 6749 section 4.1.2, RFC 9207 section 2).
#[laravel::query]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
    iss: Option<String>,
    error: Option<String>,
}

/// Receives the browser back from the issuer and signs its user in, or sends it to the sign-in page
/// with the reason. A re-authentication goes back to the passkeys of the signed-in user.
///
/// The pending sign-in is pulled first, so each answer works once.
pub async fn show(
    Query(callback): Query<Callback>,
    auth: Auth<User>,
    session: Session,
    inertia: Inertia,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Redirect> {
    let pending = session.pull::<Pending>(PENDING);
    if let Some(pending) = pending.as_ref().filter(|pending| pending.reauthentication.is_some()) {
        return confirm(&callback, pending, &auth, &session, &inertia, &request_id).await;
    }
    // A signed-in browser goes home, as from every page only a guest needs, unless it accepts an
    // invitation or switches to another vereniging.
    let invited = pending
        .as_ref()
        .is_some_and(|pending| pending.invitation.is_some() || pending.switching);
    if !invited && auth.check().await? {
        return Ok(redirect!(home::show));
    }
    let vereniging = pending.as_ref().map(|pending| pending.vereniging);
    let result = match pending {
        Some(pending) => {
            let source = request_id.to_string();
            pending
                .vereniging
                .scope(async || complete(&callback, &pending, &source).await)
                .await
        }
        None => Err(OidcError::Invalid("state").into()),
    };

    match result {
        Ok((user, without_role, notice)) => {
            auth.login(&user).await?;
            if without_role {
                SignedIn::start_one_factor(&session, user.vereniging_id, user.id);
            } else {
                SignedIn::start(&session, user.vereniging_id);
            }
            let device = KnownDevice::signed_in(&user, request.cookie(DEVICE_COOKIE), notice).await?;
            if without_role
                && user
                    .vereniging_id
                    .scope(async || SecondFactor::asked_of(&user).await)
                    .await?
            {
                return Ok(redirect!(second_factor::show)
                    .with_cookie(device)
                    .with_cookie(sign_in_verenigingen::remember(user.vereniging_id)));
            }

            Ok(Redirect::intended(home::show, ())
                .with_cookie(device)
                .with_cookie(sign_in_verenigingen::remember(user.vereniging_id)))
        }
        Err(error) => {
            let reason = match error.downcast_ref::<IssuerError>() {
                Some(IssuerError::NotInvited) => "not_invited",
                Some(IssuerError::OtherAccount) => "other_account",
                Some(IssuerError::NoAccess) => "no_access",
                _ if error.is::<InvitationError>() => "invitation_used",
                _ if error.is::<OidcError>() => "refused",
                _ => return Err(error),
            };
            // NOTE: ASVS 5.0 16.3.1: a refused sign-in is logged with ids and the check that failed.
            tracing::info!(
                request = %request_id,
                vereniging = ?vereniging.map(i64::from),
                reason = %error,
                "an issuer sign-in was refused"
            );
            inertia.flash("issuer", reason);

            Ok(redirect!(sign_in::show))
        }
    }
}

/// Checks a re-authentication of the signed-in user who asked it, and keeps the proof in the
/// session or links the issuer's account; a refusal goes back to the passkeys page with its reason.
async fn confirm(
    callback: &Callback,
    pending: &Pending,
    auth: &Auth<User>,
    session: &Session,
    inertia: &Inertia,
    request_id: &RequestId,
) -> laravel::Result<Redirect> {
    let user = auth
        .user()
        .await?
        .filter(|user| pending.reauthentication.is_some_and(|asked| asked.user == user.id));
    let link = pending.reauthentication.is_some_and(|asked| asked.link);
    let settings = pending.reauthentication.is_some_and(|asked| asked.settings);
    let mcp = pending.reauthentication.is_some_and(|asked| asked.mcp);
    let offline = pending.reauthentication.is_some_and(|asked| asked.offline());
    let result = match user {
        Some(mut user) => {
            pending
                .vereniging
                .scope(async || {
                    let (mut issuer, tokens, token) = answer(callback, pending).await?;
                    if link {
                        issuer.link(&token, &mut user).await?;
                    } else if issuer.signs_in_as(&token, &user).await? {
                        let at = token
                            .auth_time
                            .and_then(|second| Timestamp::from_second(second).ok())
                            .ok_or(OidcError::Invalid("auth_time"))?;
                        session.put(REAUTHENTICATED, Reauthenticated { user: user.id, at, mcp });
                        user.confirmed_by_issuer().await?;
                    } else {
                        return Err(OidcError::Invalid("sub").into());
                    }
                    if offline {
                        if let Some(refresh_token) = &tokens.refresh_token {
                            IssuerGrant::keep(&user, refresh_token).await?;
                        }
                        issuer
                            .saw_refresh_token(issuer.google(), tokens.refresh_token.is_some())
                            .await?;
                    }
                    issuer.confirm(&token).await
                })
                .await
        }
        None => Err(OidcError::Invalid("user").into()),
    };

    match result {
        Ok(()) if link => {
            inertia.flash("issuerLinked", true);
        }
        Ok(()) => {}
        Err(error) if matches!(error.downcast_ref(), Some(IssuerError::OtherAccount)) => {
            // NOTE: ASVS 5.0 16.3.1: a refused link is logged with ids and the check that failed.
            tracing::info!(
                request = %request_id,
                vereniging = %pending.vereniging,
                reason = %error,
                "an issuer link was refused"
            );
            inertia.flash("issuer", "other_account");
        }
        Err(error) if error.is::<OidcError>() => {
            // NOTE: ASVS 5.0 16.3.1: a refused re-authentication is logged with ids and the failed check.
            tracing::info!(
                request = %request_id,
                vereniging = %pending.vereniging,
                reason = %error,
                "an issuer re-authentication was refused"
            );
            inertia.flash("issuer", "refused");
        }
        Err(error) => return Err(error),
    }
    let back = session.pull::<Back>(issuer_reauthentications::BACK);
    if settings {
        return Ok(redirect!(sign_in_settings::index));
    }
    Ok(match back {
        Some(Back::Profiel) => redirect!(profiles::index),
        Some(Back::Sessies) => redirect!(account_sessions::index),
        Some(Back::Toestemming) => oauth_authorizations::back_to_consent(session),
        None => redirect!(account_passkeys::index),
    })
}

/// Checks the issuer's answer, exchanges the code and verifies the ID token; a re-authentication
/// must prove a sign-in since its request.
async fn answer(callback: &Callback, pending: &Pending) -> laravel::Result<(Issuer, Tokens, IdToken)> {
    let binding = &pending.binding;
    let state = callback.state.as_deref().unwrap_or_default();
    if !oidc::same(state.as_bytes(), binding.state.as_bytes()) {
        return Err(OidcError::Invalid("state").into());
    }
    if callback.error.is_some() {
        return Err(OidcError::Refused.into());
    }
    let issuer = Issuer::of(pending.vereniging).await?.ok_or(OidcError::Refused)?;
    // NOTE: RFC 9207 section 2.4: an `iss` that is present must equal the issuer, and an issuer that
    // promised it must send it.
    match &callback.iss {
        Some(iss) if *iss != issuer.issuer => return Err(OidcError::Invalid("iss parameter").into()),
        None if issuer.sends_iss => return Err(OidcError::Invalid("iss parameter").into()),
        _ => {}
    }
    let code = callback.code.as_deref().ok_or(OidcError::Invalid("code"))?;
    let redirect_uri = url::route(show, ())?;
    let client = Client {
        id: &issuer.client_id,
        redirect_uri: &redirect_uri,
    };
    let tokens = oidc::exchange(
        &issuer.token_endpoint,
        &client,
        &issuer.secret().await?,
        code,
        &binding.verifier,
    )
    .await?;
    let expected = Expected {
        issuer: &issuer.issuer,
        client_id: &issuer.client_id,
        nonce: &binding.nonce,
        algorithms: &issuer.algorithms,
        now: laravel::now().timestamp().as_second(),
        reauthenticated_after: pending.reauthentication.map(|asked| asked.at),
    };
    let token = oidc::verify(&issuer.jwks_uri, &tokens.id_token, &expected).await?;

    Ok((issuer, tokens, token))
}

/// Checks the answer, exchanges the code, verifies the ID token, finds the account or links it
/// through the invitation, and reads the userinfo; returns the user, whether the sign-in reaches no
/// role, and whether an unknown browser is told of (not for the sign-in that linked the account).
async fn complete(callback: &Callback, pending: &Pending, source: &str) -> laravel::Result<(User, bool, Notice)> {
    let (mut issuer, tokens, token) = answer(callback, pending).await?;
    let info = oidc::userinfo(&issuer.userinfo_endpoint, &tokens.access_token, &token.subject).await?;
    let (mut user, notice) = issuer.account(&token, pending.invitation).await?;
    user.confirmed_by_issuer().await?;
    if !user.admitted().await? {
        return Err(IssuerError::NoAccess.into());
    }
    issuer.keep_iban(&mut user, &info).await?;
    if let Some(refresh_token) = &tokens.refresh_token {
        IssuerGrant::keep(&user, refresh_token).await?;
    }
    issuer.saw_refresh_token(false, tokens.refresh_token.is_some()).await?;
    issuer.confirm(&token).await?;
    let one_factor = !oidc::multi_factor(&token.amr);
    // NOTE: ASVS 5.0 6.1.3 and 6.3.4 (ARCHITECTURE 4.4): the strength the `amr` proved is recorded per
    // sign-in.
    let action = if one_factor {
        AuditAction::SignedInWithOneFactor
    } else {
        AuditAction::SignedInWithMoreFactors
    };
    AuditRecord::write(Some(user.id), action, user.id.into(), Some(source)).await?;
    // NOTE: decision on #444 (2026-12-17): where the vereniging requires a passkey that cannot be
    // backed up for every role, an issuer sign-in proves none, so it reaches no role.
    let without_role = one_factor || Passkey::needs_hardware_key(&user).await?;

    Ok((user, without_role, notice))
}
