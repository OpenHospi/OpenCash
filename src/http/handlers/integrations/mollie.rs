// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Mollie page of Koppelingen: the organisation, the Mollie-saldo account beside Mollie's
//! balance, and to the penningmeester the start of the pull and the opening entry (docs/ARCHITECTURE.md 5.1).

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::Locale;
use crate::models::{Account, Bookable, CongressusKey, MollieConnection, MollieConnectionError, User, today};
use crate::mollie;

/// The connected Mollie organisation and its settings, with whether Mollie's webhooks reach
/// OpenCash; null while Mollie is not connected. The
/// penningmeester also gets `setup`: the start, the opening entry, and with a Congressus key the
/// website profiles.
pub(super) async fn details(user: &User, can_edit: bool, source: &str, request: &Request) -> laravel::Result<Value> {
    let Some(mut connection) = MollieConnection::of(user.vereniging_id).await? else {
        return Ok(Value::Null);
    };
    let english = matches!(Locale::of(request), Locale::En);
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
    let mut setup = json!({});
    if can_edit {
        setup = start_setup(user, source, &mut connection, &accounts, english).await?;
        if CongressusKey::of(user.vereniging_id).await?.is_some() {
            setup["profiles"] = profiles(&mut connection).await?;
        }
    }
    let balance = reconciliation(&mut connection).await?;

    Ok(json!({
        "organization": connection.organization_name().await?,
        "balance": balance,
        "connectedAt": connection.connected_at,
        "webhook": connection.webhook_id.is_some(),
        "congressusProfile": connection.congressus_profile,
        "automatic": match connection.automatic().await? {
            Some((by, stands_still)) => Some(json!({
                "by": by.person().await?.name,
                "at": connection.automatic_at,
                "standsStill": stands_still,
            })),
            None => None,
        },
        "start": connection.pull_from.map(|on| json!({
            "on": on,
            "account": connection.account_id.and_then(label),
        })),
        "setup": setup,
    }))
}

/// The Mollie-saldo account beside Mollie's balance now, once the account is chosen; an outage
/// shows as such, never as a zero difference.
async fn reconciliation(connection: &mut MollieConnection) -> laravel::Result<Value> {
    match connection.reconcile(today()?).await {
        Ok(Some(reconciliation)) => {
            let difference = reconciliation.difference()?;
            Ok(json!({
                "state": if difference == 0 { "agrees" } else { "differs" },
                "mollie": reconciliation.mollie,
                "ledger": reconciliation.ledger,
                "difference": difference,
            }))
        }
        Ok(None) => Ok(Value::Null),
        // NOTE: .claude/rules/reliability.md: an outage shows as such, never as a zero balance.
        Err(error) if error.downcast_ref::<MollieConnectionError>().is_some() => Ok(json!({ "state": "unreachable" })),
        Err(error) => Err(error),
    }
}

/// The choices of the penningmeester: the start and the Mollie-saldo account, which change until
/// something of Mollie is booked, then the opening entry until it is posted, or settled once the
/// balances agree.
async fn start_setup(
    user: &User,
    source: &str,
    connection: &mut MollieConnection,
    accounts: &[Bookable],
    english: bool,
) -> laravel::Result<Value> {
    let start = json!({
        "proposed": MollieConnection::proposed_start(connection.vereniging_id).await?,
        "on": connection.pull_from,
        "account": connection.account_id.map(|id| id.to_string()),
        "accounts": accounts
            .iter()
            .filter(|account| account.rgs_code.starts_with("BVorTusTon"))
            .map(|account| numbered(account, english))
            .collect::<Vec<_>>(),
        "locked": connection.booked().await?,
    });
    let opening = match connection.opening().await {
        Ok(Some(opening)) => opening,
        Ok(None) => return Ok(json!({ "start": start })),
        // NOTE: reliability: an outage shows as such, never as a zero balance.
        Err(error) if matches!(error.downcast_ref(), Some(MollieConnectionError::Mollie(_))) => {
            return Ok(json!({ "start": start, "opening": { "state": "unreachable" } }));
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
        "start": start,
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
