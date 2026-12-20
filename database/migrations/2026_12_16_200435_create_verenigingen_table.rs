// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// NOTE: PostgreSQL 18 documentation, 5.9: FORCE applies a policy to the table's owner, the role
// the application connects as. Foreign keys skip policies, so they carry the vereniging.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE FUNCTION current_vereniging() RETURNS bigint LANGUAGE sql STABLE
             RETURN nullif(current_setting('opencash.vereniging_id', true), '')::bigint",
    )
    .unprepared()
    .await?;
    // The triggers that keep the books stand aside only inside `erase_boekjaar`: it runs as the owner
    // and sets its own flag, and the app's user can never become the owner. An unset flag reads as
    // NULL, so the function never returns NULL, which would let a WHEN skip the trigger.
    // NOTE: PostgreSQL 18 documentation, CREATE TRIGGER (a statement trigger's WHEN refers to no
    // column) and SET CONSTRAINTS (only a deferrable constraint waits for the commit).
    tx.query(
        "CREATE FUNCTION retention_erasing() RETURNS boolean LANGUAGE sql STABLE
             RETURN current_user = 'opencash_owner'
                 AND current_setting('opencash.retention_erase', true) IS NOT DISTINCT FROM 'on'",
    )
    .unprepared()
    .await?;
    tx.schema()
        .create("verenigingen", |table| {
            table.id();
            table.text("name");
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
            // NOTE: docs/ARCHITECTURE.md 4.8 (owner, 2026-12-15): the floor of the buffer is a
            // setting on the algemene reserve that warns; an amount in cents, none without a floor.
            table.big_integer("buffer_floor").nullable();
            // NOTE: BW 2:48 lid 1 gives the bestuur six months after the boekjaar for the
            // jaarstukken; the statuten may shorten that, never lengthen it (BW 2:25).
            table.small_integer("jaarstukken_months").default(6);
            // NOTE: BW 2:384 lid 1 (#961): the grondslagen of the toelichting the penningmeester wrote,
            // encrypted under the vereniging's key as `verenigingen/<id>/grondslagen`; none keeps
            // OpenCash's default sentence.
            table.binary("grondslagen").nullable();
            // NOTE: Verordening (EU) 2023/2854 art. 25 and BW 2:19 lid 5, 2:24 (docs/ARCHITECTURE.md
            // 4.11): the bestuur picks the last day everything works; the OpenCash team records the
            // day a vereffening ended, and the day it records that, from which the 90 days of
            // verwerkersovereenkomst art. 17 lid 3 count when the end lies further back.
            table.date("leaves_on").nullable();
            table.date("liquidation_ended_on").nullable();
            table.date("liquidation_recorded_on").nullable();
            // NOTE: decision on #444 (2026-12-17): the penningmeester requires a passkey that cannot
            // be backed up of every role that reads the whole ledger; off until switched on.
            table.boolean("hardware_key_required").default(false);
            // The MCP-koppeling (docs/ARCHITECTURE.md 4.15): off until the penningmeester switches it on.
            table.boolean("mcp_enabled").default(false);
            // The status a suspension ends in (docs/ARCHITECTURE.md 4.1, #472).
            table.text("suspended_from").nullable();
            // NOTE: docs/ARCHITECTURE.md 4.12: the activeringsgrens and afschrijvingstermijn the
            // penningmeester sets for assets.
            table.big_integer("activeringsgrens").nullable();
            table.small_integer("afschrijvingstermijn").nullable();
            // NOTE: decision on #554 (2026-12-18) and docs/ARCHITECTURE.md 4.7: the btw-id and the
            // optional omzetbelastingnummer, encrypted under the vereniging's key as records
            // `verenigingen/<id>/btw_id` and `/omzetbelastingnummer`, so the app checks the format
            // and the admin view never names them.
            table.binary("btw_id").nullable();
            table.binary("omzetbelastingnummer").nullable();
            // NOTE: #585 (owner, 2026-12-18): an item of "Aan de slag" is done from its own data;
            // only the penningmeester's "Overslaan" is stored, as the list of skipped items.
            table.jsonb("skipped_start_items").default(db::raw!("'[]'::jsonb"));
            // The last day a role holder signed in, for the dormancy notice (docs/ARCHITECTURE.md 4.11).
            table
                .date("role_signed_in_on")
                .default(db::raw!("(now() AT TIME ZONE 'Europe/Amsterdam')::date"));
            // The days after its expense within which a declaratie is on time (#437).
            table.small_integer("declaratie_deadline_days").default(60);
            // NOTE: docs/ARCHITECTURE.md 4.3: one administration per KvK number. The role address
            // (`bestuur@`) is encrypted under the vereniging's key as `verenigingen/<id>/role_address`.
            table.text("kvk_number").nullable();
            table.binary("role_address").nullable();
            table.unique(["kvk_number"]).name("verenigingen_kvk_number_key");
            // Accounts refer to the pair, so their numbers keep the vereniging's length.
            table.unique(["id", "account_number_length"]);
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
            table.check("verenigingen_kvk_number_check", db::raw!("kvk_number ~ '^[0-9]{{8}}$'"));
            table.check("verenigingen_buffer_floor_check", db::raw!("buffer_floor >= 0"));
            table.check(
                "verenigingen_jaarstukken_months_check",
                db::raw!("jaarstukken_months BETWEEN 1 AND 6"),
            );
            table.check(
                "verenigingen_liquidation_recorded_check",
                db::raw!("(liquidation_ended_on IS NULL) = (liquidation_recorded_on IS NULL)"),
            );
            table.check(
                "verenigingen_suspended_from_check",
                db::raw!("suspended_from IS NULL OR (status = 'suspended' AND suspended_from IN ('pending', 'active', 'rejected'))"),
            );
            table.check("verenigingen_activeringsgrens_check", db::raw!("activeringsgrens > 0"));
            table.check(
                "verenigingen_afschrijvingstermijn_check",
                db::raw!("afschrijvingstermijn BETWEEN 1 AND 50"),
            );
            table.check(
                "verenigingen_skipped_start_items_check",
                db::raw!(
                    "jsonb_typeof(skipped_start_items) = 'array' AND skipped_start_items <@ '[\"overstap\", \"beginbalans\", \"congressus\", \"mollie\", \"bank\", \"bestuur\"]'::jsonb"
                ),
            );
            table.check(
                "verenigingen_declaratie_deadline_days_check",
                db::raw!("declaratie_deadline_days > 0"),
            );
        })
        .await?;
    // The schema builder has no row-level security.
    tx.query(
        "ALTER TABLE verenigingen ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
         CREATE POLICY vereniging ON verenigingen USING (id = current_vereniging());",
    )
    .unprepared()
    .await?;

    Ok(())
}
