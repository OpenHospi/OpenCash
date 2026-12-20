// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// The rekey user rewrites the ciphertext of posted entries and linked documents during a data key
// replacement, and writes the audit record of each rewrite. Column grants keep every other column
// out of its reach; the triggers of both tables let no other user rewrite that ciphertext.
// `INSERT ... RETURNING` of the audit record needs SELECT on the whole table, which holds ids only.
const GRANTS: &str = "
GRANT SELECT (id, vereniging_id, description, reason), UPDATE (description, reason)
    ON journal_entries TO opencash_rekey;
GRANT SELECT (id, vereniging_id, name, counterparty, invoice_key, invoice_key_index),
    UPDATE (name, counterparty, invoice_key, invoice_key_index) ON documents TO opencash_rekey;
GRANT SELECT, INSERT (actor_id, action, subject_id, source, mcp_grant_id) ON audit_records TO opencash_rekey;
GRANT USAGE ON SEQUENCE audit_records_id_seq TO opencash_rekey;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no grants.
    tx.query(GRANTS).unprepared().await?;

    Ok(())
}
