// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security. The scheduled fetch and a webhook call reach no
// signed-in user; the definer functions find the verenigingen to fetch for, up to their end date
// and the end of their vereffening, as the Ponto read does.
const RULES: &str = "
ALTER TABLE recommand_connections ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON recommand_connections USING (vereniging_id = current_vereniging());
ALTER TABLE recommand_documents ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON recommand_documents USING (vereniging_id = current_vereniging());

CREATE POLICY recommand_fetch ON recommand_connections FOR SELECT TO opencash_owner
    USING (current_setting('opencash.recommand_fetch', true) = 'on');
CREATE POLICY recommand_fetch ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.recommand_fetch', true) = 'on');
CREATE FUNCTION verenigingen_with_recommand(today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.recommand_fetch', 'on', true);
    RETURN QUERY SELECT c.vereniging_id FROM recommand_connections c JOIN verenigingen v ON v.id = c.vereniging_id
        WHERE v.status = 'active' AND NOT coalesce(least(v.leaves_on, v.liquidation_ended_on) < today, false)
        ORDER BY c.vereniging_id;
    PERFORM set_config('opencash.recommand_fetch', '', true);
END $$;
REVOKE ALL ON FUNCTION verenigingen_with_recommand(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_recommand(date) TO opencash;
-- A webhook call names the connection in its URL; its vereniging is read here, under the same rule.
CREATE FUNCTION recommand_webhook_vereniging(connection bigint, today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.recommand_fetch', 'on', true);
    RETURN QUERY SELECT c.vereniging_id FROM recommand_connections c JOIN verenigingen v ON v.id = c.vereniging_id
        WHERE c.id = connection AND v.status = 'active'
            AND NOT coalesce(least(v.leaves_on, v.liquidation_ended_on) < today, false);
    PERFORM set_config('opencash.recommand_fetch', '', true);
END $$;
REVOKE ALL ON FUNCTION recommand_webhook_vereniging(bigint, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION recommand_webhook_vereniging(bigint, date) TO opencash;
";

// The vereniging's link to its own Recommand team, through which it receives e-invoices over Peppol
// (docs/ARCHITECTURE.md 5.3): one per vereniging, one vereniging per team. Every document fetched
// from the team's inbox is recorded once under Recommand's document id, so a second fetch, a
// webhook retry or a document deleted since keeps nothing twice.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("recommand_connections", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // Recommand's id of the team, sent in `Recommand-Team` on every call.
            table.text("team_id");
            // Encrypted as record `recommand_connections/<id>/team_name`.
            table.binary("team_name");
            // Encrypted as record `recommand_connections/<id>/refresh_token`.
            table.binary("refresh_token");
            // The secret Recommand signs webhook calls with, which OpenCash gives it when it
            // registers its webhook; encrypted as record `recommand_connections/<id>/webhook_secret`.
            table.binary("webhook_secret");
            // Recommand's id of that webhook, until a fetch registered it.
            table.text("webhook_id").nullable();
            // The Peppol IDs of the team's companies; encrypted as record
            // `recommand_connections/<id>/peppol_id`.
            table.binary("peppol_id").nullable();
            table.foreign_id("connected_by").references("users");
            table.timestamp_tz("connected_at").use_current();
            // When OpenCash last fetched the inbox through, and how the last fetch ended, so the
            // page says why fetching stopped; `refused_token` waits for the penningmeester to link
            // Recommand again.
            table.timestamp_tz("fetched_at").nullable();
            table.text("fetch_outcome").nullable();
            table.check(
                "recommand_connections_fetch_outcome_check",
                db::raw!("fetch_outcome IN ('fetched', 'refused_token', 'unreachable', 'unreadable', 'refused')"),
            );
            table.check(
                "recommand_connections_team_check",
                db::raw!("length(team_id) BETWEEN 1 AND 128 AND length(webhook_id) BETWEEN 1 AND 128"),
            );
            table.unique(["vereniging_id"]);
            table.unique(["team_id"]);
        })
        .await?;
    tx.schema()
        .create("recommand_documents", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("recommand_id");
            // `kept` as a document, `duplicate` of a kept e-invoice, `refused` by the reader, or
            // `skipped` for a Peppol document that is no invoice or credit note.
            table.text("outcome");
            table
                .foreign_id("document_id")
                .nullable()
                .references("documents")
                .null_on_delete();
            // The key of the message that says why the reader refused it.
            table.text("reason").nullable();
            // The sender's Peppol address, encrypted as record `recommand_documents/<id>/sender`.
            table.binary("sender").nullable();
            table.timestamp_tz("fetched_at").use_current();
            table.unique(["vereniging_id", "recommand_id"]);
            table.check(
                "recommand_documents_outcome_check",
                db::raw!("outcome IN ('kept', 'duplicate', 'refused', 'skipped')"),
            );
            table.check(
                "recommand_documents_reason_check",
                db::raw!("(reason IS NOT NULL) = (outcome = 'refused') AND (reason IS NULL OR length(reason) <= 200)"),
            );
            table.check(
                "recommand_documents_id_check",
                db::raw!("length(recommand_id) BETWEEN 1 AND 128"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
