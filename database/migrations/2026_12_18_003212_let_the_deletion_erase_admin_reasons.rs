// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// `vereniging:delete` runs as the owner and erases the reasons of that vereniging's suspensions,
// lifts, questions and rejection. A DELETE with a WHERE reads the rows it deletes, so the owner sees those reasons and the
// ids of their records, and no other admin record.
// NOTE: decision on #490 (2026-12-18): a reason lives as long as the vereniging's own records;
// PostgreSQL 18 documentation, CREATE POLICY: a DELETE that reads rows needs a SELECT policy too.
const ERASE: &str = "
CREATE POLICY erase_read ON admin_audit_reasons FOR SELECT TO opencash_owner USING (true);
CREATE POLICY reasons ON admin_audit_records FOR SELECT TO opencash_owner
    USING (action IN ('vereniging_suspended', 'suspension_lifted', 'question_asked', 'vereniging_rejected'));
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no policies.
    tx.query(ERASE).unprepared().await?;

    Ok(())
}
