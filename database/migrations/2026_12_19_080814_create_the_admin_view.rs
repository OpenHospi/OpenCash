// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// The metadata the admin user reads about every vereniging, its signup with the applicant's sealed
// contact, its KvK extract, its hold,
// its bezwaar and the storage its documents take, defined once after every table it reads. The view runs as its owner, whose
// policies on these tables show every row only while the admin user's own connection reads through
// the view: that user has no privilege on the tables, so the view's columns and counts are all it
// gets.
// NOTE: docs/ARCHITECTURE.md 4.1, 4.3, 4.11 and 4.14; PostgreSQL 18 documentation, CREATE VIEW (a
// view checks the privileges and row security policies of its owner) and 9.27 (session_user is
// the user that connected).
const VIEW: &str = "
CREATE POLICY admin_metadata ON verenigingen FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
CREATE POLICY admin_metadata ON users FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
CREATE POLICY admin_metadata ON journal_entries FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
CREATE POLICY admin_metadata ON documents FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
CREATE POLICY admin_metadata ON boekjaren FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
CREATE POLICY admin_metadata ON signups FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
CREATE POLICY admin_metadata ON kvk_extracts FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');
CREATE POLICY admin_metadata ON signup_contacts FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');

-- A vereniging is on its way out once it set its end date, its vereffening ended, or it was
-- rejected; the newest hold record says whether a preservation order runs, and the newest bezwaar
-- record since when a bezwaar against its rejection runs.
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
        s.kind, s.btw_plichtig, s.duplicate_of, s.duplicate_on, d.name AS duplicate_name,
        coalesce((SELECT h.action = 'hold_started' FROM admin_audit_records h
                   WHERE h.vereniging_id = v.id AND h.action IN ('hold_started', 'hold_lifted')
                   ORDER BY h.seq DESC LIMIT 1), false) AS held,
        k.outcome AS kvk_extract,
        (SELECT o.received_on FROM admin_audit_records o
          WHERE o.vereniging_id = v.id AND o.action IN ('objection_received', 'objection_upheld', 'objection_dismissed')
          ORDER BY o.seq DESC LIMIT 1) AS objection_received_on,
        c.contact
    FROM verenigingen v LEFT JOIN signups s ON s.vereniging_id = v.id
        LEFT JOIN signup_contacts c ON c.vereniging_id = v.id
        LEFT JOIN verenigingen d ON d.id = s.duplicate_of
        LEFT JOIN kvk_extracts k ON k.vereniging_id = v.id;

-- The storage of each vereniging per boekjaar: how many documents and how many encrypted bytes,
-- never a name, a file name, a content or an amount. A document counts in the boekjaar of its
-- entry, or else in the boekjaar that holds the day it was uploaded, or in none.
CREATE VIEW admin_document_storage WITH (security_barrier) AS
    SELECT d.vereniging_id, v.name, b.id AS boekjaar_id, b.starts_on, b.ends_on,
        count(*) AS documents, sum(d.stored_bytes)::bigint AS stored_bytes
    FROM documents d
        JOIN verenigingen v ON v.id = d.vereniging_id
        LEFT JOIN journal_entries e ON e.vereniging_id = d.vereniging_id AND e.id = d.journal_entry_id
        LEFT JOIN boekjaren b ON b.vereniging_id = d.vereniging_id AND b.id = coalesce(e.boekjaar_id,
            (SELECT y.id FROM boekjaren y
              WHERE y.vereniging_id = d.vereniging_id
                AND (d.uploaded_at AT TIME ZONE 'Europe/Amsterdam')::date BETWEEN y.starts_on AND y.ends_on))
    GROUP BY d.vereniging_id, v.name, b.id, b.starts_on, b.ends_on;

-- The default privileges give the app's user every new view; these are the admin user's alone.
REVOKE ALL ON admin_verenigingen, admin_document_storage FROM opencash;
GRANT SELECT ON admin_verenigingen, admin_document_storage TO opencash_admin;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no views or policies.
    tx.query(VIEW).unprepared().await?;

    Ok(())
}
