// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE relaties ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON relaties USING (vereniging_id = current_vereniging());
";

// A relatie (#973): a member, supplier or sponsor of the vereniging that a line on a debiteuren or
// crediteuren account names, so the open items add up per relatie.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("relaties", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("kind");
            // Encrypted as records `relaties/<id>/<column>`: the name, the IBAN it pays from or is
            // paid on, and its Congressus member id.
            table.binary("name");
            table.binary("iban").nullable();
            // The blind index of the IBAN, under the field of a bank line's counterparty IBAN.
            table.binary("iban_index").nullable();
            table.binary("congressus_member").nullable();
            // The blind index of the member id, under the field of a user's Congressus member id.
            table.binary("congressus_member_index").nullable();
            table.foreign_id("user_id").nullable();
            // A member who left Congressus; the relatie stays for its lines.
            table.boolean("inactive").default(false);
            table.timestamps();
            table.check(
                "relaties_kind_check",
                db::raw!("kind IN ('lid', 'leverancier', 'sponsor', 'overig')"),
            );
            table.check("relaties_iban_check", db::raw!("(iban IS NULL) = (iban_index IS NULL)"));
            table.check(
                "relaties_congressus_member_check",
                db::raw!("(congressus_member IS NULL) = (congressus_member_index IS NULL)"),
            );
            // A value the database takes as ciphertext: the version byte and more than nonce and tag.
            table.check(
                "relaties_name_check",
                db::raw!("length(name) > 29 AND get_byte(name, 0) = 1"),
            );
            table.unique(["vereniging_id", "id"]);
            // The member sync and a booking for the member find the same relatie.
            table.unique(["vereniging_id", "congressus_member_index"]);
            table.unique(["vereniging_id", "user_id"]);
            table.index(["vereniging_id", "iban_index"]);
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
        })
        .await?;
    tx.schema()
        .alter("journal_lines", |table| {
            // Only on a debiteuren or crediteuren account, which posting checks.
            table.foreign_id("relatie_id").nullable();
            table
                .foreign(["vereniging_id", "relatie_id"])
                .references("relaties", ["vereniging_id", "id"]);
            table.index(["vereniging_id", "relatie_id"]);
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
