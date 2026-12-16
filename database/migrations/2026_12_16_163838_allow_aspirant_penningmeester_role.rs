// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db::Transaction;

// The aspirant-penningmeester reads the whole ledger and changes nothing; the existing CHECK on
// may_book already refuses booking to every kind but the penningmeester and the bestuur.
const SQL: &str = "
ALTER TABLE roles DROP CONSTRAINT roles_kind_check;
ALTER TABLE roles ADD CONSTRAINT roles_kind_check
    CHECK (kind IN ('penningmeester', 'bestuur', 'kascommissie', 'aspirant_penningmeester'));
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(SQL).unprepared().await?;

    Ok(())
}
