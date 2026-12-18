// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A KvK number in use now stops the signup at step 1, so no signup is a claim and none keeps the
// applicant's name. The view goes first, as it reads the column.
const DROP_VIEW: &str = "DROP VIEW admin_verenigingen;";

// The review reads the kind and the btw answer through the admin view, which only the admin user
// reads (docs/ARCHITECTURE.md 4.1).
const REVIEW: &str = "
CREATE VIEW admin_verenigingen WITH (security_barrier) AS
    SELECT v.id, v.name, v.slug, v.status,
        (SELECT count(*) FROM users u WHERE u.vereniging_id = v.id) AS users,
        (SELECT count(*) FROM journal_entries e WHERE e.vereniging_id = v.id) AS journal_entries,
        (SELECT count(*) FROM documents d WHERE d.vereniging_id = v.id) AS documents,
        (v.leaves_on IS NOT NULL OR v.liquidation_ended_on IS NOT NULL
            OR v.status = 'rejected' OR v.suspended_from IS NOT DISTINCT FROM 'rejected') AS leaving,
        s.submitted_at, coalesce(v.kvk_number, s.kvk_number) AS kvk_number, s.kvk_check, s.city,
        s.sign_in, s.email_domain, s.board_role, s.about, s.link, s.fast_lane,
        s.kind, s.btw_plichtig
    FROM verenigingen v LEFT JOIN signups s ON s.vereniging_id = v.id;

REVOKE ALL ON admin_verenigingen FROM opencash;
GRANT SELECT ON admin_verenigingen TO opencash_admin;
";

// NOTE: #573 (owner, 2026-12-18): the wizard asks the kind of vereniging and whether it is
// btw-plichtig, for the review. A signup made before the wizard has neither.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(DROP_VIEW).unprepared().await?;
    tx.schema()
        .alter("signups", |table| {
            table.drop_column("applicant");
            table.text("kind").nullable();
            table.boolean("btw_plichtig").nullable();
            table.check(
                "signups_kind_check",
                db::raw!("kind IN ('studievereniging', 'studentenvereniging', 'sportvereniging', 'overig')"),
            );
            table.check("signups_kind_btw_check", db::raw!("(kind IS NULL) = (btw_plichtig IS NULL)"));
        })
        .await?;
    // The schema builder has no views or grants.
    tx.query(REVIEW).unprepared().await?;

    Ok(())
}
