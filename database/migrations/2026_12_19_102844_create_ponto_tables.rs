// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

const RULES: &str = "
ALTER TABLE ponto_connections ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON ponto_connections USING (vereniging_id = current_vereniging());
ALTER TABLE ponto_accounts ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON ponto_accounts USING (vereniging_id = current_vereniging());

-- The scheduled read reaches an active vereniging only, up to its end date and the end of its
-- vereffening, as the Mollie pull does.
CREATE POLICY ponto_read ON ponto_connections FOR SELECT TO opencash_owner
    USING (current_setting('opencash.ponto_read', true) = 'on');
CREATE POLICY ponto_read ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.ponto_read', true) = 'on');
CREATE FUNCTION verenigingen_with_ponto(today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.ponto_read', 'on', true);
    RETURN QUERY SELECT c.vereniging_id FROM ponto_connections c JOIN verenigingen v ON v.id = c.vereniging_id
        WHERE v.status = 'active' AND NOT coalesce(least(v.leaves_on, v.liquidation_ended_on) < today, false)
        ORDER BY c.vereniging_id;
    PERFORM set_config('opencash.ponto_read', '', true);
END $$;
REVOKE ALL ON FUNCTION verenigingen_with_ponto(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION verenigingen_with_ponto(date) TO opencash;
-- A webhook call names the Ponto organisation only; its vereniging is read here, under the same
-- rule as the scheduled read.
CREATE FUNCTION ponto_webhook_vereniging(organization uuid, today date) RETURNS SETOF bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.ponto_read', 'on', true);
    RETURN QUERY SELECT c.vereniging_id FROM ponto_connections c JOIN verenigingen v ON v.id = c.vereniging_id
        WHERE c.organization_id = organization AND v.status = 'active'
            AND NOT coalesce(least(v.leaves_on, v.liquidation_ended_on) < today, false);
    PERFORM set_config('opencash.ponto_read', '', true);
END $$;
REVOKE ALL ON FUNCTION ponto_webhook_vereniging(uuid, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION ponto_webhook_vereniging(uuid, date) TO opencash;

-- The schema builder sets every column of a composite key to NULL; an account that leaves the
-- register of the vereniging leaves only its link.
ALTER TABLE ponto_accounts ADD CONSTRAINT ponto_accounts_bank_account_foreign
    FOREIGN KEY (vereniging_id, bank_account_id) REFERENCES bank_accounts (vereniging_id, id)
    ON DELETE SET NULL (bank_account_id);
";

// The vereniging's Ponto Connect integration (docs/ARCHITECTURE.md 5): its refresh token and the
// organisation's name encrypted under the vereniging's key, the organisation id readable for the
// webhook and the revocation without a token; one per vereniging. Each account in the integration's
// scope is linked to the registered bank account of its IBAN.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ponto_connections", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.uuid("organization_id");
            // Encrypted as record `ponto_connections/<id>/refresh_token`.
            table.binary("refresh_token");
            // Encrypted as record `ponto_connections/<id>/organization_name`.
            table.binary("organization_name");
            table.foreign_id("connected_by").references("users");
            table.timestamp_tz("connected_at").use_current();
            // When OpenCash last read every account through, and how the last read ended, so the
            // pages say why reading stopped; `refused_token` waits for the penningmeester to link
            // Ponto again.
            table.timestamp_tz("read_at").nullable();
            table.text("read_outcome").nullable();
            table.timestamp_tz("consent_mailed_for").nullable();
            table.check(
                "ponto_connections_read_outcome_check",
                db::raw!("read_outcome IN ('read', 'refused_token', 'blocked', 'unreachable', 'unreadable', 'foreign_currency', 'refused')"),
            );
            table.unique(["vereniging_id"]);
            table.unique(["organization_id"]);
        })
        .await?;
    tx.schema()
        .create("ponto_accounts", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table
                .foreign_id("ponto_connection_id")
                .references("ponto_connections")
                .cascade_on_delete();
            table.uuid("ponto_account_id");
            // `IBAN`, or another kind of reference such as a card number or an e-mail address.
            table.text("reference_type");
            // Encrypted as record `ponto_accounts/<id>/iban`; only an account whose reference is an
            // IBAN has one, and no other reference is kept.
            table.binary("iban").nullable();
            table.text("currency");
            table.foreign_id("bank_account_id").nullable();
            table.timestamp_tz("authorization_expires_at").nullable();
            table.boolean("deprecated").default(false);
            // The first day OpenCash reads, set when the account links to a bank account; uploads
            // for the IBAN keep to the days before it.
            table.date("starts_on").nullable();
            // Ponto's booked balance and when Ponto took it from the bank, to set against the ledger.
            table.big_integer("current_balance_cents").nullable();
            table.timestamp_tz("balance_at").nullable();
            table.unique(["vereniging_id", "ponto_account_id"]);
            table.check("ponto_accounts_currency_check", db::raw!("currency ~ '^[A-Z][A-Z][A-Z]$'"));
            table.check(
                "ponto_accounts_reference_type_check",
                db::raw!("reference_type ~ '^[A-Za-z]+$' AND length(reference_type) <= 32"),
            );
            // Only a euro account with an IBAN takes the place of a registered bank account.
            table.check(
                "ponto_accounts_bank_account_check",
                db::raw!("bank_account_id IS NULL OR (currency = 'EUR' AND iban IS NOT NULL AND starts_on IS NOT NULL)"),
            );
        })
        .await?;
    // The schema builder has no row-level security, and sets every column of a composite key to
    // NULL on delete.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
