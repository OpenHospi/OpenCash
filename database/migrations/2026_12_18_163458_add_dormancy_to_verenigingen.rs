// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The daily run finds the verenigingen where no role holder signed in for 12 months, then sends
// each notice inside that vereniging's own scope; the function runs as the owner, whose policy
// shows every vereniging only while the function's own setting is on, and returns ids alone. A
// notice is kept once per sign-in date and step, so a retry sends nothing twice.
// NOTE: PostgreSQL 18 documentation, CREATE FUNCTION (SECURITY DEFINER) and 5.9 "Row Security
// Policies".
const RULES: &str = "
ALTER TABLE dormancy_notices ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON dormancy_notices USING (vereniging_id = current_vereniging());
REVOKE UPDATE ON dormancy_notices FROM opencash;

CREATE POLICY dormancy_due ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.dormancy_due', true) = 'on');

CREATE FUNCTION verenigingen_with_dormancy_due(signed_in_before date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.dormancy_due', 'on', true);
    RETURN QUERY SELECT id FROM verenigingen
        WHERE role_signed_in_on <= signed_in_before
          AND status IN ('pending', 'active')
          AND leaves_on IS NULL
          AND liquidation_ended_on IS NULL;
    PERFORM set_config('opencash.dormancy_due', '', true);
END $$;

REVOKE ALL ON FUNCTION verenigingen_with_dormancy_due(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_dormancy_due(date) TO opencash;
";

// NOTE: docs/ARCHITECTURE.md 4.11 ("Inactief"): the last day a role holder signed in decides the
// notices at 12 and 18 months and the dormancy at 24; a day holds no more than the date.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("verenigingen", |table| {
            table
                .date("role_signed_in_on")
                .default(db::raw!("(now() AT TIME ZONE 'Europe/Amsterdam')::date"));
        })
        .await?;
    tx.schema()
        .create("dormancy_notices", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // The last sign-in the notice counts from, and how many months after it the notice is.
            table.date("since");
            table.small_integer("months");
            table.timestamp_tz("sent_at").use_current();
            table.unique(["vereniging_id", "since", "months"]);
            table.check(
                "dormancy_notices_months_check",
                db::raw!("months IN (12, 18) OR (months >= 24 AND months % 12 = 0)"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await.map(drop)
}
