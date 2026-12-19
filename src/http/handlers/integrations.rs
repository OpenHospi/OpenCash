// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The settings section Koppelingen: the vereniging's Congressus API key (docs/ARCHITECTURE.md 4.4),
//! Mollie account (5.1) and the bank accounts it links through Ponto (5.2).

use laravel::auth::{Authenticated, Authorizable};
use laravel::config::Section;
use laravel::http::RequestId;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use opencash_bank::MaskedIban;
use serde_json::{Value, json};

use crate::config::mollie::Mollie;
use crate::http::handlers::language::Locale;
use crate::models::{
    Account, Bookable, CongressusInvoice, CongressusKey, IntegrationPolicy, MollieConnection, MollieConnectionError,
    PontoAccount, PontoConnection, RolePolicy, User, today,
};
use crate::mollie;
use crate::ponto::PontoClient;

/// Shows the Congressus API key and whether Mollie is connected, to which organisation and since
/// when, and the Mollie-saldo account beside Mollie's balance; to the penningmeester also the
/// start of the pull and the opening entry it proposes.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    config: Section<Mollie>,
    ponto_client: Inject<PontoClient>,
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
            let balance = reconciliation(&mut connection).await?;
            Some(json!({
                "organization": connection.organization_name().await?,
                "balance": balance,
                "connectedAt": connection.connected_at,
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
            }))
        }
        None => None,
    };

    let ponto = match PontoConnection::of(user.vereniging_id).await? {
        Some(connection) => Some(ponto(&connection).await?),
        None => None,
    };

    Ok(inertia::render(
        "Settings/Koppelingen",
        props! {
            congressus,
            mollie,
            setup,
            mollieAvailable => config.app().is_some(),
            ponto,
            pontoAvailable => ponto_client.enabled(),
            canEdit => can_edit,
        },
    ))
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

/// The Ponto organisation and its accounts, each with its masked IBAN or the kind of its reference,
/// and whether OpenCash reads it: a euro account with an IBAN once the vereniging registered it.
async fn ponto(connection: &PontoConnection) -> laravel::Result<Value> {
    let mut accounts = Vec::new();
    for account in PontoAccount::of(connection.vereniging_id).await? {
        let iban = account.decrypt_iban().await?;
        let status = match (&iban, account.currency.as_str(), account.bank_account_id) {
            (None, _, _) => "noIban",
            (Some(_), "EUR", Some(_)) => "registered",
            (Some(_), "EUR", None) => "unregistered",
            (Some(_), _, _) => "notEuro",
        };
        accounts.push(json!({
            "id": account.id,
            "label": iban.map_or_else(|| account.reference_type.clone(), |iban| MaskedIban::of(&iban).to_string()),
            "currency": account.currency,
            "status": status,
            "consentEndsAt": account.authorization_expires_at,
            "deprecated": account.deprecated,
            "startsOn": account.starts_on,
        }));
    }

    Ok(json!({
        "organization": connection.decrypt_organization_name().await?,
        "connectedAt": connection.connected_at,
        "readAt": connection.read_at,
        "reauthorize": connection.reauthorize,
        "accounts": accounts,
    }))
}

fn numbered(account: &Bookable, english: bool) -> Value {
    json!({
        "value": account.id.to_string(),
        "number": account.number,
        "name": if english { &account.name_en } else { &account.name },
    })
}
