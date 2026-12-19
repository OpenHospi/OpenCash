// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// An acceptance is kept as it was made; only the deletion of the vereniging removes it.
// NOTE: AVG art. 28 lid 9 (in writing, electronically included) and docs/ARCHITECTURE.md 4.13: one
// bestuurslid accepts each text in the signup, by version and hash.
const RULES: &str = "
ALTER TABLE agreement_acceptances ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON agreement_acceptances USING (vereniging_id = current_vereniging());
REVOKE UPDATE, DELETE ON agreement_acceptances FROM opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("agreement_acceptances", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id");
            table.text("document");
            // The version the text names, and the SHA-256 of the text accepted.
            table.text("version");
            table.binary("sha256");
            table.text("function");
            table.timestamp_tz("accepted_at").use_current();
            table.unique(["vereniging_id", "document", "version"]);
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "agreement_acceptances_document_check",
                db::raw!("document IN ('verwerkersovereenkomst', 'gebruiksvoorwaarden')"),
            );
            table.check(
                "agreement_acceptances_version_check",
                // A number such as 1.0, or the day of a text without one.
                db::raw!("version ~ '^([0-9]+\\.[0-9]+|[0-9]{{4}}-[0-9]{{2}}-[0-9]{{2}})$'"),
            );
            table.check(
                "agreement_acceptances_sha256_check",
                db::raw!("octet_length(sha256) = 32"),
            );
            table.check(
                "agreement_acceptances_function_check",
                db::raw!("function IN ('voorzitter', 'secretaris', 'penningmeester', 'bestuurslid')"),
            );
        })
        .await?;
    // The schema builder has no policies or grants.
    tx.query(RULES).unprepared().await.map(drop)
}
