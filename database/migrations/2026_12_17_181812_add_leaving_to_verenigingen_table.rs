// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// `vereniging:delete` runs as the owner and deletes only a vereniging whose deletion the stichting's
// bestuur started on the admin dashboard; the owner reads those records and no other admin record.
const DELETION_STARTED: &str = "
CREATE POLICY deletion_started ON admin_audit_records FOR SELECT TO opencash_owner
    USING (action = 'deletion_started');
";

// NOTE: Verordening (EU) 2023/2854 art. 25 and BW 2:19 lid 5, 2:24 (docs/ARCHITECTURE.md 4.11): the
// bestuur picks the last day everything works; the OpenCash team records the day a vereffening ended.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table.date("leaves_on").nullable();
            table.date("liquidation_ended_on").nullable();
        })
        .await?;
    // The schema builder has no policies.
    tx.query(DELETION_STARTED).unprepared().await?;

    Ok(())
}
