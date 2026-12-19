// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security and no triggers. A movement of the daily proposal
// keeps its entry, coding and amounts once booked, so a booked payment is never booked again or
// recoded; a new data key still rewrites its description and recognition index.
const RULES: &str = "
ALTER TABLE mollie_codings ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON mollie_codings USING (vereniging_id = current_vereniging());

CREATE FUNCTION mollie_transaction_booked() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF OLD.journal_entry_id IS NOT NULL AND (
        NEW.journal_entry_id, NEW.account_id, NEW.kostenplaats_id, NEW.subkostenplaats_id, NEW.btw, NEW.kind,
        NEW.cents, NEW.deduction_cents, NEW.occurred_on, NEW.payment_id, NEW.mollie_id)
        IS DISTINCT FROM (
        OLD.journal_entry_id, OLD.account_id, OLD.kostenplaats_id, OLD.subkostenplaats_id, OLD.btw, OLD.kind,
        OLD.cents, OLD.deduction_cents, OLD.occurred_on, OLD.payment_id, OLD.mollie_id) THEN
        RAISE EXCEPTION 'a booked Mollie movement does not change'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'mollie_transactions_booked';
    END IF;
    -- Its description changes only under a new data key, or by a redaction of its entry's
    -- description to a sealed [verwijderd] that drops the recognition index; a new index key only
    -- rebuilds an index (both functions come with the redactions table).
    IF current_user = 'opencash_rekey' THEN
        RETURN NEW;
    END IF;
    IF OLD.journal_entry_id IS NOT NULL
        AND (NEW.description IS DISTINCT FROM OLD.description OR NEW.recognition IS NULL AND OLD.recognition IS NOT NULL)
        AND NOT (redacted(OLD.vereniging_id, OLD.journal_entry_id, NULL, 'description')
                 AND NEW.recognition IS NULL
                 AND (NEW.description IS NULL OR sealed_redaction(NEW.description))) THEN
        RAISE EXCEPTION 'a booked Mollie movement keeps its texts but for a redaction'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'mollie_transactions_booked';
    END IF;
    RETURN NEW;
END $$;

CREATE TRIGGER mollie_transactions_booked BEFORE UPDATE ON mollie_transactions
    FOR EACH ROW EXECUTE FUNCTION mollie_transaction_booked();
GRANT SELECT (id, vereniging_id, description), UPDATE (description) ON mollie_transactions TO opencash_rekey;
";

// The coding of the daily Mollie proposal (#706): the coding each booked payment, refund or
// chargeback got, and the rules the penningmeester keeps with Onthouden per recognition key.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mollie_codings", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // The blind index of the recognition key, as on `mollie_transactions.recognition`.
            table.binary("recognition");
            table.foreign_id("account_id");
            table.foreign_id("kostenplaats_id").nullable();
            table.foreign_id("subkostenplaats_id").nullable();
            table.text("btw").nullable();
            table.foreign_id("created_by");
            table.timestamp_tz("created_at").use_current();
            table.unique(["vereniging_id", "recognition"]);
            table.check("mollie_codings_btw_check", db::raw!("btw IN ('hoog', 'laag')"));
            table.check(
                "mollie_codings_subkostenplaats_check",
                db::raw!("subkostenplaats_id IS NULL OR kostenplaats_id IS NOT NULL"),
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
                .foreign(["vereniging_id", "created_by"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.schema()
        .alter("mollie_transactions", |table| {
            // The coding the movement was booked with in its day's proposal.
            table.foreign_id("account_id").nullable();
            table.foreign_id("kostenplaats_id").nullable();
            table.foreign_id("subkostenplaats_id").nullable();
            table.text("btw").nullable();
            table.check("mollie_transactions_btw_check", db::raw!("btw IN ('hoog', 'laag')"));
            table.check(
                "mollie_transactions_coding_check",
                db::raw!(
                    "(account_id IS NULL OR journal_entry_id IS NOT NULL) \
                     AND (subkostenplaats_id IS NULL OR kostenplaats_id IS NOT NULL) \
                     AND (kostenplaats_id IS NULL AND btw IS NULL OR account_id IS NOT NULL)"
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
            table.index(["vereniging_id", "journal_entry_id", "occurred_on"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
