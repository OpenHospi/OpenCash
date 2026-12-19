// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security and no triggers. A booked invoice keeps its figures
// and its entry, so its btw is deducted once. A movement OpenCash does not book keeps the moment
// the penningmeester marked it handled.
const RULES: &str = "
ALTER TABLE mollie_invoices ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON mollie_invoices USING (vereniging_id = current_vereniging());

CREATE FUNCTION mollie_invoice_booked() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF OLD.booked_at IS NOT NULL AND ROW(NEW.*) IS DISTINCT FROM ROW(OLD.*) THEN
        RAISE EXCEPTION 'a booked Mollie invoice does not change'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'mollie_invoices_booked';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER mollie_invoices_booked BEFORE UPDATE ON mollie_invoices
    FOR EACH ROW EXECUTE FUNCTION mollie_invoice_booked();
";

// Mollie's monthly invoice of its costs (#782): the btw it states, which the vereniging deducts in
// the tijdvak of the invoice, and the entry that moved it from the costs to the voorbelasting.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mollie_invoices", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("mollie_id");
            // The invoice number and the invoice date.
            table.text("reference");
            table.date("issued_on");
            table.big_integer("vat_cents");
            table.big_integer("gross_cents");
            // The entry that deducted the btw and the cost account it left.
            table.foreign_id("journal_entry_id").nullable();
            table.foreign_id("account_id").nullable();
            table.foreign_id("kostenplaats_id").nullable();
            table.foreign_id("subkostenplaats_id").nullable();
            table.timestamp_tz("booked_at").nullable();
            table.timestamp_tz("created_at").use_current();
            table.unique(["vereniging_id", "mollie_id"]);
            table.check(
                "mollie_invoices_entry_check",
                db::raw!(
                    "(journal_entry_id IS NULL OR booked_at IS NOT NULL) \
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
                // A booked invoice goes when the retention erases its entry.
                .cascade_on_delete();
            table.index(["vereniging_id", "booked_at", "issued_on"]);
        })
        .await?;
    tx.schema()
        .alter("mollie_transactions", |table| {
            // When the penningmeester marked a movement OpenCash does not book as handled.
            table.timestamp_tz("handled_at").nullable();
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
