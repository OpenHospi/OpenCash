// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// One row of settings for the whole platform; no tenant data. Signups start closed. The team opens
// and closes them by appending an admin audit record, and this trigger, run as the owner, sets the
// row in the same transaction, so the admin user holds no right on the row and no change goes
// unrecorded.
// NOTE: owner, 2026-12-20 (#1159); PostgreSQL 18 documentation, CREATE FUNCTION ("Writing
// SECURITY DEFINER Functions Safely") and 5.9 "Row Security Policies".
const RULES: &str = "
INSERT INTO platform_settings DEFAULT VALUES;

CREATE FUNCTION admin_audit_records_signups() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    UPDATE platform_settings SET signups_open = (NEW.action = 'signups_opened');
    RETURN NULL;
END $$;

CREATE TRIGGER signups AFTER INSERT ON admin_audit_records
    FOR EACH ROW WHEN (NEW.action IN ('signups_opened', 'signups_closed'))
    EXECUTE FUNCTION admin_audit_records_signups();
REVOKE EXECUTE ON FUNCTION admin_audit_records_signups() FROM PUBLIC;

ALTER TABLE platform_settings ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY read ON platform_settings FOR SELECT TO opencash, opencash_admin USING (true);
CREATE POLICY switch ON platform_settings FOR UPDATE TO opencash_owner USING (true) WITH CHECK (true);
REVOKE ALL ON platform_settings FROM opencash;
GRANT SELECT ON platform_settings TO opencash, opencash_admin;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("platform_settings", |table| {
            // Always true, so the table holds one row at most.
            table.boolean("id").primary().default(true);
            table.boolean("signups_open").default(false);
            table.check("platform_settings_one_row", db::raw!("id"));
        })
        .await?;
    // The schema builder has no triggers, policies or grants.
    tx.query(RULES).unprepared().await.map(drop)
}
