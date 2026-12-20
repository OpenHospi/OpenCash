// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Inloggen: the vereniging's OIDC issuer and the mail domains that route to
//! it (docs/ARCHITECTURE.md 4.4).

use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::issuer_sign_in;
use crate::models::{Connection, IntegrationPolicy, Issuer, IssuerError, IssuerKind, RolePolicy, SignInDomain, User};
use crate::oidc::{self, OidcError};

/// Shows the issuer, without its secret, and the sign-in domains with the TXT record each needs.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let issuer = Issuer::of(vereniging).await?.map(|issuer| {
        json!({
            "kind": issuer.kind,
            "issuer": issuer.issuer,
            "clientId": issuer.client_id,
            "prefillIban": issuer.prefill_iban,
            "refreshTokens": issuer.refresh_tokens,
        })
    });
    let domains: Vec<_> = SignInDomain::query()
        .filter(SignInDomain::vereniging_id.eq(vereniging))
        .order_by(SignInDomain::domain)
        .get()
        .await?
        .into_iter()
        .map(|domain| {
            json!({
                "id": domain.id,
                "domain": domain.domain,
                "verified": domain.verified_at.is_some(),
                "recordName": domain.record_name(),
                "recordValue": domain.record_value(),
                "membersSignIn": domain.members_sign_in,
            })
        })
        .collect();

    Ok(inertia::render(
        "Settings/Inloggen",
        props! {
            issuer,
            domains,
            redirectUri => url::route(issuer_sign_in::show, ())?,
            canEdit => user.can(IntegrationPolicy::connect, ()).await?,
        },
    ))
}

/// The issuer a penningmeester connects: the website or issuer address, and the client of the app
/// the vereniging made there.
#[laravel::input]
#[validate(authenticated)]
pub struct IssuerForm {
    kind: IssuerKind,
    #[validate(required.message("required"), max_length(255).message("issuerAddress"))]
    address: String,
    #[validate(required.message("required"), max_length(255).message("required"))]
    client_id: String,
    /// Empty keeps the stored secret; the secret is never sent back.
    #[validate(max_length(512).message("required"))]
    client_secret: Option<String>,
}

/// Connects the issuer from its discovery document, or changes it.
// NOTE: OpenID Connect Discovery 1.0 section 4.3: the issuer is read again at itself and must match.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<IssuerForm>,
) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    let discovery = match oidc::discover(&form.address).await {
        Ok(discovery) => discovery,
        Err(OidcError::UnsafeUrl) => invalid!(address => "issuerAddress"),
        Err(OidcError::IssuerMismatch) => invalid!(address => "issuerMismatch"),
        Err(OidcError::InvalidDiscovery(_)) => invalid!(address => "issuerUnsupported"),
        Err(_) => invalid!(address => "issuerUnreachable"),
    };
    let secret = form
        .client_secret
        .as_deref()
        .map(str::trim)
        .filter(|secret| !secret.is_empty());
    let connection = Connection {
        kind: form.kind,
        discovery,
        client_id: form.client_id.trim(),
        client_secret: secret,
    };
    match Issuer::connect(&user, connection).await {
        Err(error) if matches!(error.downcast_ref::<IssuerError>(), Some(IssuerError::SecretMissing)) => {
            invalid!(client_secret => "required")
        }
        result => result?,
    };

    Ok(redirect!(index))
}

/// Removes the issuer; its members sign in with a passkey again.
pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    Issuer::disconnect(&user).await?;

    Ok(redirect!(index))
}
