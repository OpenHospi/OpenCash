// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 5.1 (owner, 2026-12-15): the Mollie-saldo is a claim on Mollie under
// RGS BVorTusTon, so only such an account holds it.
const RULES: &str = "
CREATE FUNCTION mollie_connection_ledger() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    IF NEW.account_id IS NOT NULL AND NOT EXISTS (
        SELECT FROM accounts WHERE vereniging_id = NEW.vereniging_id AND id = NEW.account_id
           AND rgs_code LIKE 'BVorTusTon%') THEN
        RAISE EXCEPTION 'the Mollie-saldo books to a Tussenrekening ontvangsten'
            USING ERRCODE = 'check_violation', CONSTRAINT = 'mollie_connections_ledger';
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER ledger BEFORE INSERT OR UPDATE OF account_id ON mollie_connections
    FOR EACH ROW EXECUTE FUNCTION mollie_connection_ledger();

-- The schema builder sets every column of a composite key to NULL; the opening entry alone goes
-- when the retention erases its boekjaar.
ALTER TABLE mollie_connections ADD CONSTRAINT mollie_connections_opening_entry_foreign
    FOREIGN KEY (vereniging_id, opening_entry_id) REFERENCES journal_entries (vereniging_id, id)
    ON DELETE SET NULL (opening_entry_id);
";

// The start the penningmeester chose (#705): the ledger account of the Mollie-saldo, why a start
// after the proposed day was kept, and the entry that brought the account to Mollie's balance, or
// when that balance agreed with the books (#736).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("mollie_connections", |table| {
            table.foreign_id("account_id").nullable();
            // Encrypted as record `mollie_connections/<id>/start_reason`.
            table.binary("start_reason").nullable();
            table.foreign_id("opening_entry_id").nullable();
            // When Mollie's balance at the start agreed with the books, so no opening entry is due.
            table.timestamp_tz("opening_agreed_at").nullable();
            table.check(
                "mollie_connections_opening_check",
                db::raw!("opening_entry_id IS NULL OR opening_agreed_at IS NULL"),
            );
            table.check(
                "mollie_connections_start_reason_check",
                db::raw!("start_reason IS NULL OR (length(start_reason) > 29 AND get_byte(start_reason, 0) = 1)"),
            );
            table.check(
                "mollie_connections_start_check",
                db::raw!("pull_from IS NOT NULL OR (account_id IS NULL AND opening_entry_id IS NULL AND opening_agreed_at IS NULL)"),
            );
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
