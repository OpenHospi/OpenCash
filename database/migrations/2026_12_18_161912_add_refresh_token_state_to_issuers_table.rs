// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

/// Whether the issuer lists `offline_access` in its discovery document, and whether its last sign-in
/// gave a refresh token (null before the first one).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("issuers", |table| {
            table.boolean("offline_access").default(false);
            table.boolean("refresh_tokens").nullable();
        })
        .await
}
