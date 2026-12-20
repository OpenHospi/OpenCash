// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Koppelingen: a catalogue of the integrations in [`Integration::ALL`], each
//! with its own page (docs/ARCHITECTURE.md 5).

mod congressus;
mod mcp;
mod mollie;
mod ponto;
mod recommand;

use laravel::auth::{Authenticated, Authorizable};
use laravel::config::Section;
use laravel::http::RequestId;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::config::mollie::Mollie;
use crate::http::handlers::{
    congressus_keys, mcp_switches, mollie_connections, ponto_connections, recommand_connections,
};
use crate::integrations::Integration;
use crate::models::{
    CongressusKey, IntegrationPolicy, MollieConnection, PontoConnection, PontoConsent, ReadOutcome,
    RecommandConnection, RolePolicy, SyncOutcome, User, VerenigingId, ponto_consent, switched_on,
};
use crate::ponto::PontoClient;

/// Where an integration stands for the vereniging, as its card and page show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Status {
    NotConnected,
    Connected,
    /// Connected, but it waits on the penningmeester: a Mollie-saldo account to choose, a bank
    /// consent to renew, a Congressus key that expired or was refused.
    Attention,
}

/// Shows every integration as a card with its status; the penningmeester connects from there.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    mollie: Section<Mollie>,
    ponto: Inject<PontoClient>,
) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let mut integrations = Vec::with_capacity(Integration::ALL.len());
    for integration in Integration::ALL {
        integrations.push(json!({
            "slug": integration,
            "kind": integration.kind(),
            "connect": integration.connect(),
            "action": action(integration)?,
            "href": route!(show, integration.slug())?,
            "status": status(integration, user.vereniging_id).await?,
            "available": available(integration, &mollie, &ponto),
            "eligible": eligible(integration, user.vereniging_id).await?,
        }));
    }

    Ok(inertia::render(
        "Settings/Koppelingen",
        props! {
            integrations,
            canEdit => user.can(IntegrationPolicy::connect, ()).await?,
        },
    ))
}

/// Shows the page of one integration: its status, settings and Ontkoppelen, or Koppelen while it
/// is not connected.
pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(integration): Params<Integration>,
    mollie: Section<Mollie>,
    ponto: Inject<PontoClient>,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let can_edit = user.can(IntegrationPolicy::connect, ()).await?;
    let details = match integration {
        Integration::Mollie => mollie::details(&user, can_edit, &request_id.to_string(), &request).await?,
        Integration::Ponto => ponto::details(&user).await?,
        Integration::Congressus => congressus::details(user.vereniging_id).await?,
        Integration::Recommand => recommand::details(&user, can_edit).await?,
        Integration::Mcp => mcp::details(&user).await?,
    };

    Ok(inertia::render(
        integration.component(),
        props! {
            integration => json!({
                "slug": integration,
                "connect": integration.connect(),
                "action": action(integration)?,
                "status": status(integration, user.vereniging_id).await?,
                "available": available(integration, &mollie, &ponto),
                "eligible": eligible(integration, user.vereniging_id).await?,
            }),
            details,
            canEdit => can_edit,
        },
    ))
}

/// The route the Koppelen button posts to.
fn action(integration: Integration) -> laravel::Result<String> {
    match integration {
        Integration::Mollie => route!(mollie_connections::store),
        Integration::Ponto => route!(ponto_connections::store),
        Integration::Congressus => route!(congressus_keys::store),
        Integration::Recommand => route!(recommand_connections::store),
        Integration::Mcp => route!(mcp_switches::update),
    }
}

/// Whether this server can connect the integration: Mollie and Ponto need OpenCash's own app at
/// the provider; a Congressus key, Recommand, whose client OpenCash describes itself, and the
/// MCP-koppeling need nothing of the server.
fn available(integration: Integration, mollie: &Mollie, ponto: &PontoClient) -> bool {
    match integration {
        Integration::Mollie => mollie.app().is_some(),
        Integration::Ponto => ponto.enabled(),
        Integration::Congressus | Integration::Recommand | Integration::Mcp => true,
    }
}

/// Whether the vereniging may connect the integration: Peppol only with a KvK number or btw-id
/// to receive on; the others always.
async fn eligible(integration: Integration, vereniging: VerenigingId) -> laravel::Result<bool> {
    match integration {
        Integration::Recommand => RecommandConnection::eligible(vereniging).await,
        Integration::Mollie | Integration::Ponto | Integration::Congressus | Integration::Mcp => Ok(true),
    }
}

async fn status(integration: Integration, vereniging: VerenigingId) -> laravel::Result<Status> {
    let attention = match integration {
        Integration::Mollie => MollieConnection::of(vereniging)
            .await?
            .map(|connection| connection.account_id.is_none()),
        Integration::Ponto => match PontoConnection::of(vereniging).await? {
            Some(connection) => Some(
                connection.read_outcome == Some(ReadOutcome::Blocked)
                    || PontoConsent::due(vereniging, ponto_consent::BANNER).await?.is_some(),
            ),
            None => None,
        },
        Integration::Congressus => CongressusKey::of(vereniging)
            .await?
            .map(|key| matches!(key.sync_outcome, Some(SyncOutcome::Expired | SyncOutcome::Refused))),
        Integration::Recommand => RecommandConnection::of(vereniging)
            .await?
            .map(|connection| connection.relink()),
        Integration::Mcp => switched_on(vereniging).await?.then_some(false),
    };

    Ok(match attention {
        None => Status::NotConnected,
        Some(false) => Status::Connected,
        Some(true) => Status::Attention,
    })
}
