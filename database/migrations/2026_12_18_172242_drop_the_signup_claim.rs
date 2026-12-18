// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: #573 (owner, 2026-12-18): a KvK number in use stops the signup at step 1 and keeps
// nothing, so no signup records the check `in_use`.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("signups", |table| {
            table.drop_check("signups_kvk_check_check");
            table.check(
                "signups_kvk_check_check",
                db::raw!(
                    "kvk_check IN ('passed', 'not_found', 'inactive', 'other_type', 'unexpected', 'unavailable', 'none')"
                ),
            );
        })
        .await
}
