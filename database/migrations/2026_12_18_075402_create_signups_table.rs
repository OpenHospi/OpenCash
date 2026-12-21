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

// The signup marks a possible double across every vereniging the same way: the owner's policies
// show every row only while the function's own setting is on, and it returns the id of the earliest
// match and what matched, never the matched data (owner, 2026-12-20, #1264). A pair where both
// sides have a KvK number is never a double here; the number itself is unique.
const DOUBLE: &str = "
CREATE POLICY signup_double ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.signup_double', true) = 'on');
CREATE POLICY signup_double ON signups FOR SELECT TO opencash_owner
    USING (current_setting('opencash.signup_double', true) = 'on');

CREATE FUNCTION signup_double(key text, address bytea, with_kvk boolean,
                              OUT vereniging bigint, OUT reason text)
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.signup_double', 'on', true);
    SELECT s.vereniging_id, CASE WHEN s.name_key = key THEN 'name' ELSE 'address' END
      INTO vereniging, reason
      FROM signups s JOIN verenigingen v ON v.id = s.vereniging_id
     WHERE v.status <> 'rejected'
       AND (NOT with_kvk OR coalesce(v.kvk_number, s.kvk_number) IS NULL)
       AND (s.name_key = key OR s.role_address_index = address)
     ORDER BY s.submitted_at, s.vereniging_id
     LIMIT 1;
    PERFORM set_config('opencash.signup_double', '', true);
END $$;

REVOKE ALL ON FUNCTION signup_double(text, bytea, boolean) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION signup_double(text, bytea, boolean) TO opencash;
";

// The review reads a signup's metadata through the admin view, as it reads the vereniging's.
const REVIEW: &str = "
ALTER TABLE signups ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON signups USING (vereniging_id = current_vereniging());
";

// The applicant's name and e-mail address and the general e-mail address, sealed under OpenBao's
// platform key `signup-contacts`, for the review and to contact the applicant (owner, 2026-12-21,
// #1394). The app only adds a row; the admin reads it through the admin view.
// NOTE: docs/legal/privacyverklaring.md 1.1 and docs/ARCHITECTURE.md 4.3: it goes with the applicant's
// account and with the vereniging.
const CONTACT: &str = "
ALTER TABLE signup_contacts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON signup_contacts USING (vereniging_id = current_vereniging());
REVOKE ALL ON signup_contacts FROM opencash;
GRANT INSERT (vereniging_id, user_id, contact) ON signup_contacts TO opencash;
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
            // NOTE: owner, 2026-12-20 (#1264): name and plaats in lower case without diacritics or
            // extra spaces, and the platform blind index of the bestuur's general address, so a later
            // signup finds a possible double; the earliest match it found, and on what.
            table.text("name_key");
            table.binary("role_address_index");
            table.foreign_id("duplicate_of").nullable().references("verenigingen").null_on_delete();
            table.text("duplicate_on").nullable();
            table.check(
                "signups_duplicate_check",
                db::raw!("(duplicate_of IS NULL OR duplicate_on IS NOT NULL) AND (duplicate_on IS NULL OR duplicate_on IN ('name', 'address'))"),
            );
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
    tx.schema()
        .create("signup_contacts", |table| {
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.primary(["vereniging_id"]);
            table.big_integer("user_id");
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"])
                .cascade_on_delete();
            table.text("contact");
        })
        .await?;
    // The schema builder has no policies or function rights.
    tx.query(IN_USE).unprepared().await?;
    tx.query(DOUBLE).unprepared().await?;
    tx.query(REVIEW).unprepared().await?;
    tx.query(CONTACT).unprepared().await?;

    Ok(())
}
