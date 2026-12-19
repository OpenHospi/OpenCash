// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: Verordening (EU) 2023/2854 art. 25 and BW 2:19 lid 5, 2:24 (docs/ARCHITECTURE.md 4.11): the
// bestuur picks the last day everything works; the OpenCash team records the day a vereffening ended,
// and the day it records that, from which the 90 days of verwerkersovereenkomst art. 17 lid 3 count
// when the end lies further back.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.date("leaves_on").nullable();
            table.date("liquidation_ended_on").nullable();
            table.date("liquidation_recorded_on").nullable();
            table.check(
                "verenigingen_liquidation_recorded_check",
                db::raw!("(liquidation_ended_on IS NULL) = (liquidation_recorded_on IS NULL)"),
            );
        })
        .await?;

    Ok(())
}
