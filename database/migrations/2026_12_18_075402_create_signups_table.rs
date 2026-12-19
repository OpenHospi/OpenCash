// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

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
const REVIEW: &str = "
ALTER TABLE signups ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON signups USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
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
            // NOTE: #573 (owner, 2026-12-18): the wizard asks the kind of vereniging and whether it
            // is btw-plichtig, for the review.
            table.text("kind").nullable();
            table.boolean("btw_plichtig").nullable();
            table.check(
                "signups_kvk_check_check",
                db::raw!(
                    "kvk_check IN ('passed', 'not_found', 'inactive', 'other_type', 'unexpected', 'unavailable', 'none')"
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
                "signups_kind_check",
                db::raw!("kind IN ('studievereniging', 'studentenvereniging', 'sportvereniging', 'overig')"),
            );
            table.check("signups_kind_btw_check", db::raw!("(kind IS NULL) = (btw_plichtig IS NULL)"));
            table.check("signups_sign_in_check", db::raw!("sign_in IN ('passkey', 'congressus')"));
            table.check(
                "signups_board_role_check",
                db::raw!("board_role IN ('voorzitter', 'secretaris', 'penningmeester', 'bestuurslid')"),
            );
        })
        .await?;
    // The schema builder has no policies or function rights.
    tx.query(IN_USE).unprepared().await?;
    tx.query(REVIEW).unprepared().await?;

    Ok(())
}
