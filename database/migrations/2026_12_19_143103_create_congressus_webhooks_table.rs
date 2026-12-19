// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security. A call reaches no signed-in user and names only
// its URL token; the definer function finds the vereniging, up to its end date, by the token's hash.
const RULES: &str = "
ALTER TABLE congressus_webhooks ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON congressus_webhooks USING (vereniging_id = current_vereniging());
CREATE POLICY congressus_hook ON congressus_webhooks FOR SELECT TO opencash_owner
    USING (current_setting('opencash.congressus_hook', true) = 'on');

CREATE FUNCTION congressus_webhook_vereniging(token bytea, today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    found bigint;
BEGIN
    PERFORM set_config('opencash.congressus_hook', 'on', true);
    SELECT vereniging_id INTO found FROM congressus_webhooks WHERE token_hash = token;
    PERFORM set_config('opencash.congressus_hook', '', true);
    RETURN QUERY SELECT reached FROM verenigingen_with_congressus_key(today) AS reached WHERE reached = found;
END $$;
REVOKE ALL ON FUNCTION congressus_webhook_vereniging(bytea, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION congressus_webhook_vereniging(bytea, date) TO opencash;
";

// The webhooks OpenCash registered in a vereniging's Congressus administration, one per signal,
// each called at a URL with its own random token (Congressus API v30, "Webhooks"). A row without
// a Congressus id waits for its registration, whose check call it answers without acting.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("congressus_webhooks", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("signal");
            // The SHA-256 of the token in the URL; the token itself is never stored.
            table.binary("token_hash");
            table.big_integer("congressus_id").nullable();
            // Encrypted as record `congressus_webhooks/<id>/signing_secret`.
            table.binary("signing_secret").nullable();
            table.timestamp_tz("created_at").use_current();
            table.unique(["token_hash"]);
            table.unique(["vereniging_id", "signal"]);
            table.check(
                "congressus_webhooks_signal_check",
                db::raw!("signal IN ('member', 'group_membership')"),
            );
            table.check(
                "congressus_webhooks_token_check",
                db::raw!("length(token_hash) = 32"),
            );
            table.check(
                "congressus_webhooks_registered_check",
                db::raw!("(congressus_id IS NULL) = (signing_secret IS NULL) AND (signing_secret IS NULL OR (length(signing_secret) >= 29 AND get_byte(signing_secret, 0) = 1))"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
