// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The Ponto page of Koppelingen: the organisation and the bank accounts it links (docs/ARCHITECTURE.md 5.2).

use opencash_bank::MaskedIban;
use serde_json::{Value, json};

use crate::http::handlers::te_verwerken;
use crate::models::{PontoAccount, PontoConnection, PontoConsent, PontoRead, User};

/// The Ponto organisation and its accounts, each with its masked IBAN or the kind of its reference,
/// and whether OpenCash reads it: a euro account with an IBAN once the vereniging registered it.
/// With it the consent that ends soon or ended, for `user` when they may renew it. Null while Ponto
/// is not connected.
pub(super) async fn details(user: &User) -> laravel::Result<Value> {
    let vereniging = user.vereniging_id;
    let Some(connection) = PontoConnection::of(vereniging).await? else {
        return Ok(Value::Null);
    };
    let mut accounts = Vec::new();
    for account in PontoAccount::of(vereniging).await? {
        let iban = account.decrypt_iban().await?;
        let status = match (&iban, account.currency.as_str(), account.bank_account_id) {
            (None, _, _) => "noIban",
            (Some(_), "EUR", Some(_)) => "registered",
            (Some(_), "EUR", None) => "unregistered",
            (Some(_), _, _) => "notEuro",
        };
        accounts.push(json!({
            "id": account.id,
            "bankCode": iban.as_deref().and_then(te_verwerken::bank_code),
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
        "reading": PontoRead::running(vereniging).await?,
        "reauthorize": connection.reauthorize(),
        "accounts": accounts,
        "consent": PontoConsent::banner(user).await?,
    }))
}
