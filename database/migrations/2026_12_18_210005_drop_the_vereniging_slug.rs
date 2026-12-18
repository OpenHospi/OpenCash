// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// No address of OpenCash names a vereniging any more (#709): the invitation carries its vereniging
// in the signed link, and sign-in finds the account by its address. The slug, its check and the
// policy that showed one row by it go.
const SLUG: &str = "
DROP POLICY sign_in ON verenigingen;
ALTER TABLE verenigingen DROP COLUMN slug;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(SLUG).unprepared().await?;

    Ok(())
}
