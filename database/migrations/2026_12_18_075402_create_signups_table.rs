// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 4.3: one administration per KvK number; a second signup with a
// number in use is a claim, which keeps the number on its signup only. The role address
// (`bestuur@`) is encrypted under the vereniging's key as `verenigingen/<id>/role_address`.
const VERENIGINGEN: &str = "
ALTER TABLE verenigingen
    ADD COLUMN kvk_number text UNIQUE CONSTRAINT verenigingen_kvk_number_check CHECK (kvk_number ~ '^[0-9]{8}$'),
    ADD COLUMN role_address bytea;
";

// The signup finds a number in use across every vereniging, so the function runs as the owner,
// whose policy shows every row only while the function's own setting is on, and returns a boolean
// alone. The advisory lock holds until the signup's transaction ends, so two signups with one
// number never both pass the check.
// NOTE: PostgreSQL 18 documentation, CREATE FUNCTION (SECURITY DEFINER), 5.9 "Row Security
// Policies" and 9.28.10 (pg_advisory_xact_lock).
const IN_USE: &str = "
CREATE POLICY kvk_number_in_use ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.kvk_number_in_use', true) = 'on');

CREATE FUNCTION kvk_number_in_use(number text) RETURNS boolean
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    found boolean;
BEGIN
    PERFORM pg_advisory_xact_lock(hashtextextended('kvk_number:' || number, 0));
    PERFORM set_config('opencash.kvk_number_in_use', 'on', true);
    SELECT EXISTS (SELECT FROM verenigingen WHERE kvk_number = number) INTO found;
    PERFORM set_config('opencash.kvk_number_in_use', '', true);
    RETURN found;
END $$;

REVOKE ALL ON FUNCTION kvk_number_in_use(text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION kvk_number_in_use(text) TO opencash;
";

// The review reads a signup's metadata through the admin view, as it reads the vereniging's.
// NOTE: docs/ARCHITECTURE.md 4.1: the admin user reads the view only; the policy shows the rows to
// the view's owner while the admin user's own connection reads.
const REVIEW: &str = "
ALTER TABLE signups ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON signups USING (vereniging_id = current_vereniging());
CREATE POLICY admin_metadata ON signups FOR SELECT TO opencash_owner USING (session_user = 'opencash_admin');

CREATE OR REPLACE VIEW admin_verenigingen WITH (security_barrier) AS
    SELECT v.id, v.name, v.slug, v.status,
        (SELECT count(*) FROM users u WHERE u.vereniging_id = v.id) AS users,
        (SELECT count(*) FROM journal_entries e WHERE e.vereniging_id = v.id) AS journal_entries,
        (SELECT count(*) FROM documents d WHERE d.vereniging_id = v.id) AS documents,
        (v.leaves_on IS NOT NULL OR v.liquidation_ended_on IS NOT NULL
            OR v.status = 'rejected' OR v.suspended_from IS NOT DISTINCT FROM 'rejected') AS leaving,
        s.submitted_at, coalesce(v.kvk_number, s.kvk_number) AS kvk_number, s.kvk_check, s.city,
        s.sign_in, s.email_domain, s.board_role, s.about, s.link, s.applicant, s.fast_lane
    FROM verenigingen v LEFT JOIN signups s ON s.vereniging_id = v.id;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder adds no column to an existing table with a named check.
    tx.query(VERENIGINGEN).unprepared().await?;
    tx.schema()
        .create("signups", |table| {
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.primary(["vereniging_id"]);
            table.timestamp_tz("submitted_at").use_current();
            table.text("kvk_number").nullable();
            table.text("kvk_check");
            table.text("city");
            table.text("sign_in");
            table.text("email_domain");
            table.text("board_role");
            table.text("about").nullable();
            table.text("link").nullable();
            // The applicant's name under the application key, only for a claim (ARCHITECTURE 4.3).
            table.text("applicant").nullable();
            table.boolean("fast_lane");
            table.check(
                "signups_kvk_check_check",
                db::raw!(
                    "kvk_check IN ('passed', 'not_found', 'inactive', 'other_type', 'unexpected', 'unavailable', 'in_use', 'none')"
                ),
            );
            table.check(
                "signups_kvk_number_check",
                db::raw!("(kvk_check = 'none') = (kvk_number IS NULL) AND (kvk_number IS NULL OR kvk_number ~ '^[0-9]{{8}}$')"),
            );
            // NOTE: docs/ARCHITECTURE.md 4.3: a vereniging without KvK number gives a short
            // description and one public link for the review.
            table.check(
                "signups_about_check",
                db::raw!("(kvk_check = 'none') = (about IS NOT NULL AND link IS NOT NULL)"),
            );
            table.check(
                "signups_applicant_check",
                db::raw!("applicant IS NULL OR kvk_check = 'in_use'"),
            );
            table.check("signups_sign_in_check", db::raw!("sign_in IN ('passkey', 'congressus')"));
            table.check(
                "signups_board_role_check",
                db::raw!("board_role IN ('voorzitter', 'secretaris', 'penningmeester', 'bestuurslid')"),
            );
            // NOTE: docs/ARCHITECTURE.md 4.3 (owner, 2026-12-15): only a passed KvK check, a number
            // not in use and a sign-in through the vereniging's Congressus issuer move a signup to
            // the front; the name check stays with the application.
            table.check(
                "signups_fast_lane_check",
                db::raw!("NOT fast_lane OR (kvk_check = 'passed' AND sign_in = 'congressus')"),
            );
        })
        .await?;
    // The schema builder has no policies, views or function rights.
    tx.query(IN_USE).unprepared().await?;
    tx.query(REVIEW).unprepared().await?;

    Ok(())
}
