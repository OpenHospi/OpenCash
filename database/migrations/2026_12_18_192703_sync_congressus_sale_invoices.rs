// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security, no grants and no functions.
const RULES: &str = "
ALTER TABLE congressus_invoices ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON congressus_invoices USING (vereniging_id = current_vereniging());

-- The daily run finds the approved verenigingen with a Congressus key, up to their end date and the
-- end of their vereffening, when they read only. It answers ids alone.
CREATE POLICY congressus_sync ON congressus_keys FOR SELECT TO opencash_owner
    USING (current_setting('opencash.congressus_sync', true) = 'on');
CREATE POLICY congressus_sync ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.congressus_sync', true) = 'on');
CREATE FUNCTION verenigingen_with_congressus_key(today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.congressus_sync', 'on', true);
    RETURN QUERY SELECT k.vereniging_id FROM congressus_keys k
        JOIN verenigingen v ON v.id = k.vereniging_id
        WHERE v.status = 'active' AND NOT coalesce(least(v.leaves_on, v.liquidation_ended_on) < today, false);
    PERFORM set_config('opencash.congressus_sync', '', true);
END $$;
REVOKE EXECUTE ON FUNCTION verenigingen_with_congressus_key(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_congressus_key(date) TO opencash;
";

// The Congressus sale invoices of a vereniging, once each on their Congressus id, and how the last
// sync ended (docs/ARCHITECTURE.md 4.4, #697).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("congressus_invoices", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.big_integer("congressus_id");
            table.date("invoice_date").nullable();
            table.text("status");
            // Ten-thousandths of a euro, the scale Congressus states amounts in.
            table.big_integer("price_inclusive_vat");
            table.big_integer("price_exclusive_vat");
            table.big_integer("vat");
            table.big_integer("price_paid");
            table.big_integer("price_unpaid");
            // Encrypted as record `congressus_invoices/<id>/details`.
            table.binary("details");
            table.timestamp_tz("synced_at").use_current();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "congressus_id"]);
            table.check(
                "congressus_invoices_status_check",
                db::raw!("status IN ('open', 'pending_payment', 'late', 'reminded', 'paid', 'uncollectible')"),
            );
        })
        .await?;
    tx.schema()
        .alter("congressus_keys", |table| {
            table.text("sync_outcome").nullable();
            table.timestamp_tz("synced_at").nullable();
            table.timestamp_tz("sync_attempted_at").nullable();
            table.jsonb("refused").default(db::raw!("'[]'::jsonb"));
            table.check(
                "congressus_keys_sync_outcome_check",
                db::raw!("sync_outcome IN ('synced', 'expired', 'refused', 'no_financial_module', 'unreachable')"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
