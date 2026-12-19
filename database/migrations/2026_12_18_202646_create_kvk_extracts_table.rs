// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security. A passed extract moves a pending vereniging to the
// front of the review queue, and the admin page shows the outcome (docs/ARCHITECTURE.md 4.3).
const RULES: &str = "
ALTER TABLE kvk_extracts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON kvk_extracts USING (vereniging_id = current_vereniging());
";

// What the check of a signed KvK extract found, one per vereniging; the PDF itself is never kept
// (docs/ARCHITECTURE.md 4.3).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("kvk_extracts", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.string("outcome");
            table.string("kvk_number").nullable();
            table.string("name").nullable();
            table.string("rechtsvorm").nullable();
            table.timestamp_tz("signed_at").nullable();
            table.string("signer_serial").nullable();
            table.string("signer_issuer").nullable();
            table.string("sha256");
            table.boolean("uploader_is_bestuurder").nullable();
            table.foreign_id("uploaded_by").references("users");
            table.timestamp_tz("checked_at").use_current();
            table.unique(["vereniging_id"]);
            table.check(
                "kvk_extracts_outcome_check",
                db::raw!(
                    "outcome IN ('passed', 'unreadable', 'unsigned', 'altered', 'wrong_signer', 'untrusted', \
                     'revoked', 'revocation_unavailable', 'too_old', 'other_kvk_number', 'other_legal_form', \
                     'unknown_legal_form')"
                ),
            );
            table.check("kvk_extracts_sha256_check", db::raw!("sha256 ~ '^[0-9a-f]{{64}}$'"));
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
