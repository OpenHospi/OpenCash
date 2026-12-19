// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security, NULLS NOT DISTINCT, triggers or grants.
const RULES: &str = "
ALTER TABLE congressus_invoices ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON congressus_invoices USING (vereniging_id = current_vereniging());

ALTER TABLE congressus_revenue_accounts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON congressus_revenue_accounts USING (vereniging_id = current_vereniging());
-- One account per invoice type, a type Congressus leaves empty included, and percentage.
ALTER TABLE congressus_revenue_accounts ADD CONSTRAINT congressus_revenue_accounts_key
    UNIQUE NULLS NOT DISTINCT (vereniging_id, invoice_type, vat_percentage);

-- A booked invoice goes with its entry; an invoice left unbooked goes with its boekjaar.
CREATE FUNCTION congressus_invoices_erase() RETURNS trigger LANGUAGE plpgsql
    SET search_path = public, pg_temp AS $$
BEGIN
    DELETE FROM congressus_invoices i
     WHERE i.vereniging_id = NEW.vereniging_id AND i.invoice_date <= NEW.ends_on;
    RETURN NULL;
END $$;
CREATE TRIGGER congressus_invoices_erase AFTER UPDATE OF erased_on ON boekjaren
    FOR EACH ROW WHEN (OLD.erased_on IS NULL AND NEW.erased_on IS NOT NULL)
    EXECUTE FUNCTION congressus_invoices_erase();

-- A redaction of the description of an invoice's entry rewrites its details once, in the
-- redaction's transaction; after that only a new data key changes them, and the sync leaves them
-- (redacted() comes with the redactions table).
CREATE FUNCTION congressus_invoice_redacted() RETURNS trigger LANGUAGE plpgsql
    SET search_path = public, pg_temp AS $$
BEGIN
    IF current_user = 'opencash_rekey' THEN
        RETURN NEW;
    END IF;
    IF (NEW.details, NEW.redacted_at) IS NOT DISTINCT FROM (OLD.details, OLD.redacted_at)
        OR OLD.redacted_at IS NULL AND NEW.redacted_at IS NOT NULL
           AND (redacted(OLD.vereniging_id, OLD.journal_entry_id, NULL, 'description')
                OR redacted(OLD.vereniging_id, OLD.write_off_entry_id, NULL, 'description'))
        OR OLD.redacted_at IS NULL AND NEW.redacted_at IS NULL THEN
        RETURN NEW;
    END IF;
    RAISE EXCEPTION 'the details of a redacted Congressus invoice are kept'
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'congressus_invoices_redacted';
END $$;
CREATE TRIGGER redacted BEFORE UPDATE ON congressus_invoices
    FOR EACH ROW EXECUTE FUNCTION congressus_invoice_redacted();
GRANT SELECT (id, vereniging_id, details), UPDATE (details) ON congressus_invoices TO opencash_rekey;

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

// The Congressus sale invoices of a vereniging, once each on their Congressus id
// (docs/ARCHITECTURE.md 4.4, #697), and what Te verwerken made of them (#58).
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
            // The period a contributie invoice charges, as Congressus states it; the end may be
            // open.
            table.date("contribution_start").nullable();
            table.date("contribution_end").nullable();
            // Encrypted as record `congressus_invoices/<id>/details`.
            table.binary("details");
            table.timestamp_tz("synced_at").use_current();
            // What became of the invoice in Te verwerken (docs/ARCHITECTURE.md 4.4, #58).
            table.foreign_id("journal_entry_id").nullable();
            table.foreign_id("write_off_entry_id").nullable();
            table.timestamp_tz("skipped_at").nullable();
            // When a redaction took the personal data out of the details.
            table.timestamp_tz("redacted_at").nullable();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "congressus_id"]);
            table.unique(["vereniging_id", "journal_entry_id"]);
            table.unique(["vereniging_id", "write_off_entry_id"]);
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "write_off_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                .cascade_on_delete();
            table.check(
                "congressus_invoices_skipped_check",
                db::raw!("skipped_at IS NULL OR journal_entry_id IS NULL"),
            );
            table.check(
                "congressus_invoices_write_off_check",
                db::raw!("write_off_entry_id IS NULL OR journal_entry_id IS NOT NULL"),
            );
            table.check(
                "congressus_invoices_redacted_check",
                db::raw!("redacted_at IS NULL OR journal_entry_id IS NOT NULL"),
            );
            table.check(
                "congressus_invoices_contribution_check",
                db::raw!("contribution_end IS NULL OR contribution_start IS NOT NULL AND contribution_end >= contribution_start"),
            );
            table.check(
                "congressus_invoices_status_check",
                db::raw!("status IN ('open', 'pending_payment', 'late', 'reminded', 'paid', 'uncollectible')"),
            );
        })
        .await?;
    // The revenue account the penningmeester remembered per invoice type and btw percentage.
    tx.schema()
        .create("congressus_revenue_accounts", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("invoice_type").nullable();
            // Ten-thousandths of a percent, as Congressus states it.
            table.big_integer("vat_percentage");
            table.foreign_id("account_id");
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table.check(
                "congressus_revenue_accounts_type_check",
                db::raw!(
                    "invoice_type IN ('event_participation', 'webshop', 'contribution', 'planning', 'rental', 'donation')"
                ),
            );
            table.check(
                "congressus_revenue_accounts_percentage_check",
                db::raw!("vat_percentage >= 0"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
