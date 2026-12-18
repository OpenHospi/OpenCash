// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE recurring_bookings ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON recurring_bookings USING (vereniging_id = current_vereniging());
";

// A recurring booking (#604): a booking form the penningmeester repeats every month, quarter or
// year, which OpenCash proposes in Te verwerken from its next date until its end date.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("recurring_bookings", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // Encrypted as records `recurring_bookings/<id>/<column>`: the booking form as JSON, and
            // the counterparty's IBAN a bank line must come from to match.
            table.binary("form");
            table.binary("iban").nullable();
            // The blind index of the IBAN, under the field of a bank line's counterparty IBAN.
            table.binary("iban_index").nullable();
            // Of Geld uit and Geld in: the kas or bank account and the cents it changes by, signed
            // as a bank line's amount, so a bank line finds the due booking it pays.
            table.foreign_id("account_id").nullable();
            table.big_integer("cents").nullable();
            table.text("interval");
            table.date("starts_on");
            // The date of the next booking OpenCash proposes.
            table.date("next_on");
            table.date("ends_on").nullable();
            table.foreign_id("created_by");
            table.timestamp_tz("created_at").use_current();
            table.check(
                "recurring_bookings_interval_check",
                db::raw!("interval IN ('monthly', 'quarterly', 'yearly')"),
            );
            table.check("recurring_bookings_next_on_check", db::raw!("next_on >= starts_on"));
            table.check("recurring_bookings_ends_on_check", db::raw!("ends_on >= starts_on"));
            table.check(
                "recurring_bookings_cents_check",
                db::raw!("(account_id IS NULL) = (cents IS NULL) AND cents <> 0"),
            );
            table.check("recurring_bookings_iban_check", db::raw!("(iban IS NULL) = (iban_index IS NULL)"));
            // A value the database takes as ciphertext: the version byte and more than nonce and tag.
            table.check(
                "recurring_bookings_form_check",
                db::raw!("length(form) > 29 AND get_byte(form, 0) = 1 AND (iban IS NULL OR length(iban) > 29)"),
            );
            table.index(["vereniging_id", "next_on"]);
            table
                .foreign(["vereniging_id", "account_id"])
                .references("accounts", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "created_by"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
