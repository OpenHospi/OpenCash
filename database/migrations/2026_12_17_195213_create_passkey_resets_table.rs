// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A reset of another user's passkeys (ASVS 5.0 6.5.6, 6.4.6; decision on #443). The penningmeester
// resets at once; a penningmeester's own reset is proposed by one bestuurslid and confirmed by a
// second. A handover to a new person (#853) is a reset with the new person's name, and the holder
// may hand over the own account at once. A proposal ends confirmed, withdrawn by its proposer or expired after 7 days, and only an
// open one blocks a new proposal for the same user. The builder has no partial index or policy.
const RULES: &str = "
CREATE UNIQUE INDEX passkey_resets_open ON passkey_resets (vereniging_id, user_id)
    WHERE confirmed_at IS NULL AND withdrawn_at IS NULL AND expired_at IS NULL;
ALTER TABLE passkey_resets ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON passkey_resets USING (vereniging_id = current_vereniging());
";

// The scheduled expiry finds the verenigingen with an open proposal proposed before a moment, then
// expires each one inside that vereniging's own scope. The function runs as its owner, whose policy
// shows every proposal only while the function's own setting is on, and returns ids alone. An
// infinite or missing moment is a bug in the caller, refused loudly; the app's clock is injected
// (tests travel), so the database does not compare the moment with its own now().
// NOTE: PostgreSQL 18 documentation, CREATE FUNCTION (SECURITY DEFINER) and 5.9 "Row Security
// Policies" (a policy applies only to the roles it names).
const EXPIRY: &str = "
CREATE POLICY expiry ON passkey_resets FOR SELECT TO opencash_owner
    USING (current_setting('opencash.passkey_reset_expiry', true) = 'on');

CREATE FUNCTION verenigingen_with_open_passkey_resets(proposed_before timestamptz) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF proposed_before IS NULL OR NOT isfinite(proposed_before) THEN
        RAISE EXCEPTION 'the cutoff % is no finite moment', proposed_before
            USING ERRCODE = 'invalid_parameter_value';
    END IF;
    PERFORM set_config('opencash.passkey_reset_expiry', 'on', true);
    RETURN QUERY SELECT DISTINCT vereniging_id FROM passkey_resets
        WHERE confirmed_at IS NULL AND withdrawn_at IS NULL AND expired_at IS NULL
            AND proposed_at < proposed_before;
    PERFORM set_config('opencash.passkey_reset_expiry', '', true);
END $$;

REVOKE ALL ON FUNCTION verenigingen_with_open_passkey_resets(timestamptz) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_open_passkey_resets(timestamptz) TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("passkey_resets", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id");
            table.foreign_id("proposed_by");
            table.timestamp_tz("proposed_at").use_current();
            table.foreign_id("confirmed_by").nullable();
            table.timestamp_tz("confirmed_at").nullable();
            table.timestamp_tz("withdrawn_at").nullable();
            table.timestamp_tz("expired_at").nullable();
            table.boolean("handover").default(false);
            // The new person's name of a handover, encrypted as record `passkey_resets/<id>/handover_name`,
            // until the handover is carried out, withdrawn or expired.
            table.binary("handover_name").nullable();
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "proposed_by"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "confirmed_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "passkey_resets_confirmed_check",
                db::raw!("(confirmed_by IS NULL) = (confirmed_at IS NULL)"),
            );
            table.check(
                "passkey_resets_other_check",
                db::raw!(
                    "(user_id <> proposed_by AND user_id IS DISTINCT FROM confirmed_by)
                     OR (handover AND proposed_by = user_id AND confirmed_by = user_id)"
                ),
            );
            table.check(
                "passkey_resets_ended_check",
                db::raw!("num_nonnulls(confirmed_at, withdrawn_at, expired_at) <= 1"),
            );
            table.check(
                "passkey_resets_handover_name_check",
                db::raw!(
                    "(handover_name IS NULL OR (handover AND length(handover_name) >= 29 AND get_byte(handover_name, 0) = 1))
                     AND (NOT handover OR handover_name IS NOT NULL OR confirmed_at IS NOT NULL OR withdrawn_at IS NOT NULL
                          OR expired_at IS NOT NULL)"
                ),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;
    tx.query(EXPIRY).unprepared().await?;

    Ok(())
}
