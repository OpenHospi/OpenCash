// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db::{self, Transaction};

// A role is a kind of the whole vereniging; a commissie grants none. The aspirant-penningmeester
// reads the whole ledger and changes nothing, so only the penningmeester and the bestuur may book.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id");
            table.text("kind");
            table.date("appointed_on").nullable();
            table.boolean("may_book").default(false);
            table.foreign_id("proposed_by").nullable();
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "proposed_by"])
                .references("users", ["vereniging_id", "id"]);
            // One role per user in the vereniging keeps the bestuur out of the kascommissie (BW 2:48 lid 2).
            table.unique(["vereniging_id", "user_id"]);
            table.check(
                "roles_kind_check",
                db::raw!("kind IN ('penningmeester', 'bestuur', 'kascommissie', 'aspirant_penningmeester')"),
            );
            table.check(
                "roles_appointed_on_check",
                db::raw!("(appointed_on IS NOT NULL) = (kind = 'kascommissie')"),
            );
            table.check(
                "roles_may_book_check",
                db::raw!("CASE kind WHEN 'penningmeester' THEN may_book WHEN 'bestuur' THEN true ELSE NOT may_book END"),
            );
            table.check(
                "roles_proposed_by_check",
                db::raw!("proposed_by IS NULL OR kind = 'bestuur'"),
            );
        })
        .await?;
    tx.query(
        "ALTER TABLE roles ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON roles USING (vereniging_id = current_vereniging());",
    )
    .unprepared()
    .await?;

    Ok(())
}
