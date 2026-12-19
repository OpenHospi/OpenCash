// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: docs/ARCHITECTURE.md 5.1 (owner, 2026-12-15): the Mollie-saldo is a claim on Mollie under
// RGS BVorTusTon, so only such an account holds it.
const RULES: &str = "
ALTER TABLE mollie_connections ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON mollie_connections USING (vereniging_id = current_vereniging());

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

// The vereniging's own Mollie account, connected through Mollie Connect (docs/ARCHITECTURE.md 5.1):
// its refresh token and organisation encrypted under the vereniging's key, one per vereniging.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("mollie_connections", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // Encrypted as record `mollie_connections/<id>/refresh_token`.
            table.binary("refresh_token");
            // Encrypted as record `mollie_connections/<id>/organization`.
            table.binary("organization");
            table.foreign_id("connected_by").references("users");
            table.timestamp_tz("connected_at").use_current();
            // The Mollie website profile Congressus takes its payments through, which the
            // penningmeester marks; its payments settle Congressus invoices on Debiteuren.
            table.text("congressus_profile").nullable();
            // The day the penningmeester chose at connect, which the first pull reads back to, and
            // the newest balance transaction the pull has read.
            table.date("pull_from").nullable();
            table.text("pulled_until").nullable();
            // The start the penningmeester chose (#705): the ledger account of the Mollie-saldo, why
            // a start after the proposed day was kept, and the entry that brought the account to
            // Mollie's balance, or when that balance agreed with the books (#736).
            table.foreign_id("account_id").nullable();
            // Encrypted as record `mollie_connections/<id>/start_reason`.
            table.binary("start_reason").nullable();
            table.foreign_id("opening_entry_id").nullable();
            table.timestamp_tz("opening_agreed_at").nullable();
            // Who turned on booking Mollie's proposals without a click, and when; off when empty.
            table.foreign_id("automatic_by").nullable();
            table.timestamp_tz("automatic_at").nullable();
            // The webhook subscription that starts the pull sooner, and its signing secret,
            // encrypted as record `mollie_connections/<id>/webhook_secret`.
            table.text("webhook_id").nullable();
            table.binary("webhook_secret").nullable();
            table.check(
                "mollie_connections_webhook_check",
                db::raw!("(webhook_id IS NULL) = (webhook_secret IS NULL) AND (webhook_secret IS NULL OR (length(webhook_secret) > 29 AND get_byte(webhook_secret, 0) = 1))"),
            );
            table.unique(["vereniging_id"]);
            table
                .foreign(["vereniging_id", "automatic_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "mollie_connections_automatic_check",
                db::raw!("(automatic_by IS NULL) = (automatic_at IS NULL)"),
            );
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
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
        })
        .await?;
    // The schema builder has no row-level security or trigger, and sets every column of a
    // composite key to NULL on delete.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
