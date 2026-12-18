// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// No address of OpenCash names a vereniging any more (#709), so the admin pages show no slug.
const VIEW: &str = "
DROP VIEW admin_verenigingen;
CREATE VIEW admin_verenigingen WITH (security_barrier) AS
    SELECT v.id, v.name, v.status,
        (SELECT count(*) FROM users u WHERE u.vereniging_id = v.id) AS users,
        (SELECT count(*) FROM journal_entries e WHERE e.vereniging_id = v.id) AS journal_entries,
        (SELECT count(*) FROM documents d WHERE d.vereniging_id = v.id) AS documents,
        (v.leaves_on IS NOT NULL OR v.liquidation_ended_on IS NOT NULL
            OR v.status = 'rejected' OR v.suspended_from IS NOT DISTINCT FROM 'rejected') AS leaving,
        s.submitted_at, coalesce(v.kvk_number, s.kvk_number) AS kvk_number, s.kvk_check, s.city,
        s.sign_in, s.email_domain, s.board_role, s.about, s.link, s.fast_lane,
        s.kind, s.btw_plichtig,
        coalesce((SELECT h.action = 'hold_started' FROM admin_audit_records h
                   WHERE h.vereniging_id = v.id AND h.action IN ('hold_started', 'hold_lifted')
                   ORDER BY h.seq DESC LIMIT 1), false) AS held
    FROM verenigingen v LEFT JOIN signups s ON s.vereniging_id = v.id;
REVOKE ALL ON admin_verenigingen FROM opencash;
GRANT SELECT ON admin_verenigingen TO opencash_admin;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(VIEW).unprepared().await?;

    Ok(())
}
