// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// NOTE: Verordening (EU) 2023/2854 art. 25 and BW 2:19 lid 5, 2:24 (docs/ARCHITECTURE.md 4.11): the
// bestuur picks the last day everything works; the OpenCash team records the day a vereffening ended.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.date("leaves_on").nullable();
            table.date("liquidation_ended_on").nullable();
        })
        .await?;

    Ok(())
}
