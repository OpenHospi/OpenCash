// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: PostgreSQL 18 documentation, 5.9: FORCE applies a policy to the table's owner, the role
// the application connects as. Foreign keys skip policies, so they carry the vereniging.
// The sign-in link /v/<slug> names a vereniging before anyone is signed in, so the policy `sign_in`
// shows the one row whose slug the transaction set in `opencash.slug`, and no other.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE FUNCTION current_vereniging() RETURNS bigint LANGUAGE sql STABLE
             RETURN nullif(current_setting('opencash.vereniging_id', true), '')::bigint",
    )
    .unprepared()
    .await?;
    tx.schema()
        .create("verenigingen", |table| {
            table.id();
            table.text("name");
            table.text("slug").unique();
            // NOTE: docs/ARCHITECTURE.md 4.3: a new vereniging starts pending; what reaches third
            // parties waits for the OpenCash team.
            table.text("status").default("pending");
            table.small_integer("account_number_length").default(4);
            // The penningmeester turns the layer of subkostenplaatsen on; off, the selects hide it.
            table.boolean("subkostenplaatsen").default(false);
            // NOTE: Wet Vpb 1969 art. 2 lid 8: a vereniging owes vpb only for an onderneming it
            // runs, apart from the btw.
            table.boolean("vpb_plichtig").default(false);
            table.boolean("voorraad").default(false);
            table.boolean("boekverkoop").default(false);
            // NOTE: docs/ARCHITECTURE.md 4.5 (#391): OpenCash warns once a kostenplaats books this
            // share of its begrote lasten; above 100% it is over budget.
            table.small_integer("budget_warning_percent").default(80);
            // Accounts refer to the pair, so their numbers keep the vereniging's length.
            table.unique(["id", "account_number_length"]);
            table.check(
                "verenigingen_slug_check",
                db::raw!("slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(slug) <= 63"),
            );
            table.check(
                "verenigingen_status_check",
                db::raw!("status IN ('pending', 'active', 'rejected', 'suspended')"),
            );
            table.check(
                "verenigingen_budget_warning_percent_check",
                db::raw!("budget_warning_percent BETWEEN 1 AND 100"),
            );
            table.check(
                "verenigingen_account_number_length_check",
                db::raw!("account_number_length IN (4, 5, 6)"),
            );
        })
        .await?;
    // The schema builder has no row-level security.
    tx.query(
        "ALTER TABLE verenigingen ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON verenigingen USING (id = current_vereniging());
         CREATE POLICY sign_in ON verenigingen FOR SELECT USING (slug = current_setting('opencash.slug', true));",
    )
    .unprepared()
    .await?;

    Ok(())
}
