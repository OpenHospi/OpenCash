// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Koppelingen: the vereniging's Congressus API key (docs/ARCHITECTURE.md 4.4)
//! and Mollie account (5.1).

use laravel::auth::{Authenticated, Authorizable};
use laravel::config::Section;
use laravel::http::RequestId;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::config::mollie::Mollie;
use crate::http::handlers::home;
use crate::http::handlers::language::Locale;
use crate::models::{
    Account, Bookable, CongressusInvoice, CongressusKey, IntegrationPolicy, MollieConnection, MollieConnectionError,
    RolePolicy, User, today,
};
use crate::mollie;

/// Shows the Congressus API key and whether Mollie is connected, to which organisation and since
/// when; to the penningmeester also the start of the pull and the opening entry it proposes.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    config: Section<Mollie>,
    request_id: RequestId,
    request: Request,
) -> laravel::Result<Page> {
    user.authorize(RolePolicy::view, ()).await?;
    let key = CongressusKey::of(user.vereniging_id).await?;
    let congressus = match &key {
        Some(key) => Some(json!({
            "savedAt": key.saved_at,
            "syncOutcome": key.sync_outcome,
            "syncedAt": key.synced_at,
            "syncAttemptedAt": key.sync_attempted_at,
            "refused": key.refused,
            "invoices": CongressusInvoice::query()
                .filter(CongressusInvoice::vereniging_id.eq(user.vereniging_id))
                .count()
                .await?,
        })),
        None => None,
    };
    let can_edit = user.can(IntegrationPolicy::connect, ()).await?;
    let english = matches!(Locale::of(&request), Locale::En);
    let mut setup = json!({});
    let mollie = match MollieConnection::of(user.vereniging_id).await? {
        Some(mut connection) => {
            let accounts = Account::bookable(user.vereniging_id, today()?).await?;
            let label = |id| {
                accounts.iter().find(|account| account.id == id).map(|account| {
                    format!(
                        "{} {}",
                        account.number,
                        if english { &account.name_en } else { &account.name }
                    )
                })
            };
            if can_edit {
                setup = start_setup(&user, &request_id.to_string(), &mut connection, &accounts, english).await?;
                if key.is_some() {
                    setup["profiles"] = profiles(&mut connection).await?;
                }
            }
            Some(json!({
                "organization": connection.organization_name().await?,
                "connectedAt": connection.connected_at,
                "congressusProfile": connection.congressus_profile,
                "automatic": match connection.automatic_by {
                    Some(by) => Some(json!({
                        "by": User::query()
                            .filter(User::vereniging_id.eq(user.vereniging_id) & User::id.eq(by))
                            .first_or_fail()
                            .await?
                            .person()
                            .await?
                            .name,
                        "at": connection.automatic_at,
                    })),
                    None => None,
                },
                "start": connection.pull_from.map(|on| json!({
                    "on": on,
                    "account": connection.account_id.and_then(label),
                })),
            }))
        }
        None => None,
    };

    Ok(inertia::render(
        "Settings/Koppelingen",
        props! {
            shell => home::shell(&user).await?,
            congressus,
            mollie,
            setup,
            mollieAvailable => config.app().is_some(),
            canEdit => can_edit,
        },
    ))
}

/// The choices of the penningmeester: the proposed start and the Mollie-saldo accounts until the
/// start is chosen, then the opening entry until it is posted, or settled once the balances agree.
async fn start_setup(
    user: &User,
    source: &str,
    connection: &mut MollieConnection,
    accounts: &[Bookable],
    english: bool,
) -> laravel::Result<Value> {
    if connection.pull_from.is_none() {
        return Ok(json!({
            "proposedStart": MollieConnection::proposed_start(connection.vereniging_id).await?,
            "saldoAccounts": accounts
                .iter()
                .filter(|account| account.rgs_code.starts_with("BVorTusTon"))
                .map(|account| numbered(account, english))
                .collect::<Vec<_>>(),
        }));
    }
    let opening = match connection.opening().await {
        Ok(Some(opening)) => opening,
        Ok(None) => return Ok(json!({})),
        // NOTE: reliability: an outage shows as such, never as a zero balance.
        Err(error) if matches!(error.downcast_ref(), Some(MollieConnectionError::Mollie(_))) => {
            return Ok(json!({ "opening": { "state": "unreachable" } }));
        }
        Err(error) => return Err(error),
    };
    let difference = opening.difference()?;
    // NOTE: Mollie OpenAPI, `get-balance-report`: the balance at the start does not change, so an
    // opening that agrees is settled once and Mollie is not asked again.
    if difference == 0 {
        connection.settle_opening(user, source).await?;
    }

    Ok(json!({
        "opening": {
            "state": if difference == 0 { "agrees" } else { "proposed" },
            "on": opening.on,
            "mollie": opening.mollie,
            "ledger": opening.ledger,
            "difference": difference,
        },
        "ledgerAccounts": accounts
            .iter()
            .filter(|account| Some(account.id) != connection.account_id)
            .map(|account| numbered(account, english))
            .collect::<Vec<_>>(),
    }))
}

/// The website profiles of the Mollie organisation, to mark the one Congressus takes its payments
/// through; `"unreachable"` when Mollie does not answer.
async fn profiles(connection: &mut MollieConnection) -> laravel::Result<Value> {
    let listed = async {
        let access = connection.access().await?;
        Ok::<_, laravel::Error>(mollie::profiles(&access).await.map_err(MollieConnectionError::from)?)
    }
    .await;
    match listed {
        Ok(profiles) => Ok(json!(profiles)),
        // NOTE: reliability: an outage shows as such, never as an empty list.
        Err(error) if matches!(error.downcast_ref(), Some(MollieConnectionError::Mollie(_))) => {
            Ok(json!("unreachable"))
        }
        Err(error) => Err(error),
    }
}

fn numbered(account: &Bookable, english: bool) -> Value {
    json!({
        "value": account.id.to_string(),
        "number": account.number,
        "name": if english { &account.name_en } else { &account.name },
    })
}
