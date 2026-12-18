// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

/// The member's IBAN as Congressus's `bank` scope gave it at the last sign-in, encrypted as record
/// `users/<id>/issuer_iban`, with the blind index the declaratie IBAN has.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.binary("issuer_iban").nullable();
            table.binary("issuer_iban_index").nullable();
        })
        .await
}
