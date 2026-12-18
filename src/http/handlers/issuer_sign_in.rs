// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::auth::Auth;
use laravel::http::RequestId;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::prelude::*;
use laravel::url;
use serde::{Deserialize, Serialize};

use crate::http::handlers::{home, sign_in};
use crate::http::middleware::SignedIn;
use crate::models::{
    AuditAction, AuditRecord, DEVICE_COOKIE, Issuer, IssuerError, IssuerGrant, KnownDevice, Notice, Passkey, User,
    VerenigingId,
};
use crate::oidc::{self, Binding, Client, Expected, OidcError};

const PENDING: &str = "issuer_sign_in";

/// A sign-in that waits for the issuer's answer: the vereniging and what the request bound.
#[derive(Serialize, Deserialize)]
struct Pending {
    vereniging: VerenigingId,
    binding: Binding,
}

/// Sends the browser to the vereniging's issuer, or returns `None` when it has none.
///
/// # Errors
///
/// Returns the database's error, and an [`OidcError`] when the stored endpoint no longer parses.
pub(crate) async fn leave(
    vereniging: VerenigingId,
    session: &Session,
    inertia: &Inertia,
) -> laravel::Result<Option<HttpResponse>> {
    let Some(issuer) = vereniging.scope(async || Issuer::of(vereniging).await).await? else {
        return Ok(None);
    };
    let binding = Binding::new();
    let redirect_uri = url::route(show, ())?;
    let client = Client {
        id: &issuer.client_id,
        redirect_uri: &redirect_uri,
    };
    let location = oidc::authorization_url(&issuer.authorization_endpoint, &client, issuer.scopes(), &binding)?;
    session.put(PENDING, Pending { vereniging, binding });

    Ok(Some(inertia.location(location)))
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
/// with the reason.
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

            Ok(Redirect::intended(home::show, ()).with_cookie(device))
        }
        Err(error) => {
            let reason = match error.downcast_ref::<IssuerError>() {
                Some(IssuerError::NoEmail) => "no_email",
                Some(IssuerError::EmailTaken) => "email_taken",
                Some(IssuerError::NotAdmitted) => "not_admitted",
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

/// Checks the answer, exchanges the code, verifies the ID token, reads the userinfo and finds or
/// makes the account; returns the user, whether the sign-in reaches no role, and whether an
/// unknown browser is told of (not for the sign-in that made the account).
async fn complete(callback: &Callback, pending: &Pending, source: &str) -> laravel::Result<(User, bool, Notice)> {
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
    };
    let token = oidc::verify(&issuer.jwks_uri, &tokens.id_token, &expected).await?;
    let info = oidc::userinfo(&issuer.userinfo_endpoint, &tokens.access_token, &token.subject).await?;
    let (user, notice) = issuer.account(&token, &info).await?;
    if let Some(refresh_token) = &tokens.refresh_token {
        IssuerGrant::keep(&user, refresh_token).await?;
    }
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
