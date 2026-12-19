// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security and no triggers. A booked settlement keeps its
// figures and its entry, so Mollie's costs are booked once.
const RULES: &str = "
ALTER TABLE mollie_settlements ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON mollie_settlements USING (vereniging_id = current_vereniging());

CREATE FUNCTION mollie_settlement_booked() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF OLD.booked_at IS NOT NULL AND ROW(NEW.*) IS DISTINCT FROM ROW(OLD.*) THEN
        RAISE EXCEPTION 'a booked Mollie settlement does not change'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'mollie_settlements_booked';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER mollie_settlements_booked BEFORE UPDATE ON mollie_settlements
    FOR EACH ROW EXECUTE FUNCTION mollie_settlement_booked();
";

// A settlement Mollie paid out (#769): the figures of its periods, each summed at four decimals and
// rounded once, and the entry that booked its costs against the Mollie-saldo.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mollie_settlements", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("mollie_id");
            // The day in Europe/Amsterdam Mollie settled it.
            table.date("settled_on");
            // What Mollie paid out, the revenue it counted and the costs it withheld, with their btw
            // and the part of the costs the btw is on.
            table.big_integer("amount_cents");
            table.big_integer("revenue_cents");
            table.big_integer("costs_cents");
            table.big_integer("btw_cents");
            table.big_integer("taxed_cents");
            // The entry that booked the costs and the cost account it booked them on.
            table.foreign_id("journal_entry_id").nullable();
            table.foreign_id("account_id").nullable();
            table.foreign_id("kostenplaats_id").nullable();
            table.foreign_id("subkostenplaats_id").nullable();
            table.timestamp_tz("booked_at").nullable();
            table.timestamp_tz("created_at").use_current();
            table.unique(["vereniging_id", "mollie_id"]);
            table.check(
                "mollie_settlements_costs_check",
                db::raw!("costs_cents = revenue_cents - amount_cents"),
            );
            table.check(
                "mollie_settlements_entry_check",
                db::raw!(
                    "(journal_entry_id IS NULL AND account_id IS NULL OR booked_at IS NOT NULL) \
                     AND (journal_entry_id IS NULL) = (account_id IS NULL) \
                     AND (subkostenplaats_id IS NULL OR kostenplaats_id IS NOT NULL)"
                ),
            );
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id"])
                .references("kostenplaatsen", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "kostenplaats_id", "subkostenplaats_id"])
                .references("subkostenplaatsen", ["vereniging_id", "kostenplaats_id", "id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                // A booked settlement goes when the retention erases its entry.
                .cascade_on_delete();
            table.index(["vereniging_id", "booked_at", "settled_on"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
