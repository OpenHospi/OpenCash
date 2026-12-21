// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Inloggen: how members sign in, the vereniging's OIDC issuer, the mail
//! domains that route to a generic one (docs/ARCHITECTURE.md 4.4) and the hardware-key requirement.

use laravel::auth::{Authenticated, Authorizable};
use laravel::container::Inject;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::json;
use webauthn_rs::prelude::Webauthn;

use crate::http::handlers::{account_passkeys, issuer_sign_in};
use crate::models::{
    Admission, CongressusKey, Connection, GOOGLE, IntegrationPolicy, Issuer, IssuerError, IssuerKind, LedgerPolicy,
    MICROSOFT, RolePolicy, SignInDomain, User, Vereniging,
};
use crate::oidc::{self, OidcError};

/// Shows the issuer, without its secret, who signs in through it, the sign-in domains with the TXT
/// record each needs, and the challenge of the fresh sign-in the penningmeester's test asks.
pub async fn index(
    webauthn: Inject<Webauthn>,
    Authenticated(user): Authenticated<User>,
    session: Session,
) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let vereniging = user.vereniging_id;
    let can_edit = user.can(IntegrationPolicy::connect, ()).await?;
    let issuer = Issuer::of(vereniging).await?;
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
    let members = match &issuer {
        Some(issuer) if issuer.kind == IssuerKind::Congressus => {
            let key = CongressusKey::of(vereniging).await?;
            let users = User::query()
                .filter(User::vereniging_id.eq(vereniging) & User::admitted_by.eq(Admission::Congressus))
                .filter(User::left_at.is_null())
                .count()
                .await?;
            Some(json!({
                "key": key.is_some(),
                "signIn": key.is_some_and(|key| key.members_sign_in),
                "users": users,
            }))
        }
        _ => None,
    };
    let test = match &issuer {
        Some(_) if can_edit && user.issuer_subject_index.is_none() => {
            account_passkeys::start_confirmation(&webauthn, &user, &session).await?
        }
        _ => None,
    };
    let issuer = issuer.map(|issuer| {
        json!({
            "provider": issuer.provider(),
            "issuer": issuer.issuer,
            "clientId": issuer.client_id,
            "prefillIban": issuer.prefill_iban,
            "refreshTokens": issuer.refresh_tokens,
            "confirmed": issuer.confirmed_at.is_some(),
            "vouchesEmail": issuer.vouches_email,
        })
    });

    Ok(inertia::render(
        "Settings/Inloggen",
        props! {
            issuer,
            members,
            domains,
            redirectUri => url::route(issuer_sign_in::show, ())?,
            canEdit => can_edit,
            linked => user.issuer_subject_index.is_some(),
            test => test,
            hardwareKey => Vereniging::hardware_key_required(vereniging).await?,
            canRequireHardwareKey => user.can(LedgerPolicy::configure, ()).await?,
        },
    ))
}

/// The provider a penningmeester picks; Microsoft and Google are generic issuers whose address
/// OpenCash knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Congressus,
    Microsoft,
    Google,
    Generic,
}

/// The issuer a penningmeester connects: the provider, its address (the Congressus website, the
/// Microsoft tenant or the issuer URL; none for Google), and the client of the app the vereniging
/// made there.
#[laravel::input]
#[validate(authenticated)]
pub struct IssuerForm {
    provider: Provider,
    #[validate(max_length(255).message("issuerAddress"))]
    address: Option<String>,
    #[validate(required.message("required"), max_length(255).message("required"))]
    client_id: String,
    /// Empty keeps the stored secret; the secret is never sent back.
    #[validate(max_length(512).message("required"))]
    client_secret: Option<String>,
}

/// Returns the issuer address of a Microsoft Entra ID tenant, given as its id or a domain of it.
// NOTE: Microsoft identity platform, OpenID Connect metadata: a single tenant's issuer is
// `https://login.microsoftonline.com/<tenant>/v2.0`; `common`, `organizations` and `consumers` name
// many tenants and have no fixed issuer.
fn microsoft(tenant: &str) -> Option<String> {
    let tenant = tenant.trim().to_lowercase();
    let named = !tenant.is_empty()
        && tenant.len() <= 253
        && tenant
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.')
        && !matches!(tenant.as_str(), "common" | "organizations" | "consumers");

    named.then(|| format!("{MICROSOFT}{tenant}/v2.0"))
}

/// Connects the issuer from its discovery document, or changes it; it waits for a sign-in through it
/// before it is listed.
// NOTE: OpenID Connect Discovery 1.0 section 4.3: the issuer is read again at itself and must match.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<IssuerForm>,
) -> laravel::Result<Redirect> {
    user.authorize(IntegrationPolicy::connect, ()).await?;
    let typed = form.address.as_deref().map(str::trim).unwrap_or_default();
    let address = match form.provider {
        Provider::Google => GOOGLE.to_owned(),
        _ if typed.is_empty() => invalid!(address => "required"),
        Provider::Microsoft => match microsoft(typed) {
            Some(address) => address,
            None => invalid!(address => "issuerTenant"),
        },
        Provider::Congressus | Provider::Generic => typed.to_owned(),
    };
    let discovery = match oidc::discover(&address).await {
        Ok(discovery) => discovery,
        Err(OidcError::UnsafeUrl) => invalid!(address => "issuerAddress"),
        Err(OidcError::IssuerMismatch) => invalid!(address => "issuerMismatch"),
        Err(OidcError::InvalidDiscovery(_)) => invalid!(address => "issuerUnsupported"),
        Err(_) => invalid!(address => "issuerUnreachable"),
    };
    let congressus = form.provider == Provider::Congressus;
    if discovery.congressus != congressus {
        invalid!(address => if congressus { "issuerNotCongressus" } else { "issuerIsCongressus" });
    }
    let secret = form
        .client_secret
        .as_deref()
        .map(str::trim)
        .filter(|secret| !secret.is_empty());
    let connection = Connection {
        kind: if congressus {
            IssuerKind::Congressus
        } else {
            IssuerKind::Generic
        },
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
