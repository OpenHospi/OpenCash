// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.5 "Uitbetalen": the penningmeester chooses between a SEPA payment
// file (pain.001) of approved declaraties and paying them by hand.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.text("declaratie_payout").default("hand");
            table.check(
                "verenigingen_declaratie_payout_check",
                db::raw!("declaratie_payout IN ('hand', 'sepa')"),
            );
        })
        .await
}
