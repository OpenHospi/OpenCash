// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.12 (owner, 2026-12-18 on #599): a tijdvak filed from the package
// before a switch is marked as filed elsewhere, on the date the penningmeester gives or none.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("btw_aangiften", |table| {
            table.boolean("elsewhere").default(false);
            table.date("aangegeven_on").nullable().change();
            table.check(
                "btw_aangiften_aangegeven_on_check",
                db::raw!("elsewhere OR aangegeven_on IS NOT NULL"),
            );
        })
        .await?;

    Ok(())
}
