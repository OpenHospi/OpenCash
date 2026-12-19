// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security or views. A passed extract moves a pending
// vereniging to the front of the review queue, and the admin page shows the outcome
// (docs/ARCHITECTURE.md 4.3).
const RULES: &str = "
ALTER TABLE kvk_extracts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON kvk_extracts USING (vereniging_id = current_vereniging());
CREATE POLICY admin_metadata ON kvk_extracts FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');

DROP VIEW admin_verenigingen;
CREATE VIEW admin_verenigingen WITH (security_barrier) AS
    SELECT v.id, v.name, v.status,
        (SELECT count(*) FROM users u WHERE u.vereniging_id = v.id) AS users,
        (SELECT count(*) FROM journal_entries e WHERE e.vereniging_id = v.id) AS journal_entries,
        (SELECT count(*) FROM documents d WHERE d.vereniging_id = v.id) AS documents,
        (v.leaves_on IS NOT NULL OR v.liquidation_ended_on IS NOT NULL
            OR v.status = 'rejected' OR v.suspended_from IS NOT DISTINCT FROM 'rejected') AS leaving,
        s.submitted_at, coalesce(v.kvk_number, s.kvk_number) AS kvk_number, s.kvk_check, s.city,
        s.sign_in, s.email_domain, s.board_role, s.about, s.link,
        CASE WHEN k.outcome = 'passed' AND k.uploader_is_bestuurder THEN true
            WHEN s.vereniging_id IS NOT NULL THEN false END AS fast_lane,
        s.kind, s.btw_plichtig,
        coalesce((SELECT h.action = 'hold_started' FROM admin_audit_records h
                   WHERE h.vereniging_id = v.id AND h.action IN ('hold_started', 'hold_lifted')
                   ORDER BY h.seq DESC LIMIT 1), false) AS held,
        k.outcome AS kvk_extract
    FROM verenigingen v LEFT JOIN signups s ON s.vereniging_id = v.id
        LEFT JOIN kvk_extracts k ON k.vereniging_id = v.id;
REVOKE ALL ON admin_verenigingen FROM opencash;
GRANT SELECT ON admin_verenigingen TO opencash_admin;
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
