// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security or trigger. The scheduled pull runs for no signed-in user, so
// a definer function lists the verenigingen with a Mollie connection, like the issuer grant check.
const RULES: &str = "
ALTER TABLE mollie_transactions ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON mollie_transactions USING (vereniging_id = current_vereniging());

-- A movement of the daily proposal keeps its entry, coding and amounts once booked, so a booked
-- payment is never booked again or recoded; a new data key still rewrites its description and
-- recognition index.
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

CREATE POLICY mollie_pull ON mollie_connections FOR SELECT TO opencash_owner
    USING (current_setting('opencash.mollie_pull', true) = 'on');
CREATE POLICY mollie_pull ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.mollie_pull', true) = 'on');

-- The pull reaches an active vereniging only, up to its end date and the end of its vereffening:
-- a suspended one or one that reads only writes nothing new.
CREATE FUNCTION verenigingen_with_mollie(today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.mollie_pull', 'on', true);
    RETURN QUERY SELECT c.vereniging_id FROM mollie_connections c JOIN verenigingen v ON v.id = c.vereniging_id
        WHERE v.status = 'active' AND NOT coalesce(least(v.leaves_on, v.liquidation_ended_on) < today, false)
        ORDER BY c.vereniging_id;
    PERFORM set_config('opencash.mollie_pull', '', true);
END $$;

REVOKE ALL ON FUNCTION verenigingen_with_mollie(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_mollie(date) TO opencash;

-- A webhook arrives for no signed-in user and names its connection in the URL; this finds the
-- vereniging whose secret checks the signature, only while the pull reaches it.
CREATE FUNCTION mollie_webhook_vereniging(connection bigint, today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    found bigint;
BEGIN
    PERFORM set_config('opencash.mollie_pull', 'on', true);
    SELECT vereniging_id INTO found FROM mollie_connections WHERE id = connection AND webhook_id IS NOT NULL;
    PERFORM set_config('opencash.mollie_pull', '', true);
    RETURN QUERY SELECT reached FROM verenigingen_with_mollie(today) AS reached WHERE reached = found;
END $$;

REVOKE ALL ON FUNCTION mollie_webhook_vereniging(bigint, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION mollie_webhook_vereniging(bigint, date) TO opencash;
";

// Every movement on the vereniging's Mollie balance, as the scheduled pull reads it from the
// Balances API (docs/ARCHITECTURE.md 5.1): a payment, refund or chargeback waits here for the daily
// proposal, a transfer or a fee for its settlement. The balance transaction's id books it once.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mollie_transactions", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // Mollie's own ids: the balance transaction, and the payment and settlement it names.
            table.text("mollie_id");
            table.text("kind");
            table.text("payment_id").nullable();
            table.text("settlement_id").nullable();
            // The payment link and website profile a payment came through, which key its coding.
            table.text("payment_link_id").nullable();
            table.text("profile_id").nullable();
            // The amount that moved before Mollie's deductions, and the deductions, signed as
            // Mollie sends them: a refund is negative, a fee too.
            table.big_integer("cents");
            table.big_integer("deduction_cents");
            // The day in Europe/Amsterdam the payment was paid, else the day of the movement.
            table.date("occurred_on");
            // Encrypted as record `mollie_transactions/<id>/description`: Mollie's description of
            // the payment, refund or chargeback.
            table.binary("description").nullable();
            // The blind index of the recognition key (payment link, else profile and description).
            table.binary("recognition").nullable();
            table.foreign_id("journal_entry_id").nullable();
            // The coding the movement was booked with in its day's proposal.
            table.foreign_id("account_id").nullable();
            table.foreign_id("kostenplaats_id").nullable();
            table.foreign_id("subkostenplaats_id").nullable();
            table.text("btw").nullable();
            // When the penningmeester marked a movement OpenCash does not book as handled.
            table.timestamp_tz("handled_at").nullable();
            table.timestamp_tz("created_at").use_current();
            table.unique(["vereniging_id", "mollie_id"]);
            table.index(["vereniging_id", "payment_id"]);
            table.index(["vereniging_id", "recognition"]);
            table.check(
                "mollie_transactions_description_check",
                db::raw!("description IS NULL OR (length(description) > 29 AND get_byte(description, 0) = 1)"),
            );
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
            // A booked movement goes when the retention erases its entry.
            table
                .foreign(["vereniging_id", "journal_entry_id"])
                .references("journal_entries", ["vereniging_id", "id"])
                .cascade_on_delete();
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
