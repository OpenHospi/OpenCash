// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A logo is public branding, not bookkeeping, so it is kept outside the vereniging's envelope
// encryption (#992). The vereniging reads and replaces its own; the team's decision is an admin
// record, which these triggers, run as the owner inside the vereniging's scope, write onto the logo
// and, for a rejection, into the notices the bestuur is mailed. The admin user reads the logos that
// wait through its view only: the name of the vereniging and the image.
// NOTE: docs/ARCHITECTURE.md 4.1 and 4.3; PostgreSQL 18 documentation, CREATE VIEW (a view checks
// the privileges and row security policies of its owner).
const RULES: &str = "
ALTER TABLE vereniging_logos ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON vereniging_logos USING (vereniging_id = current_vereniging());
-- The app keeps a new image; only the team's decision, through the trigger below, marks one.
REVOKE INSERT, UPDATE ON vereniging_logos FROM opencash;
GRANT INSERT (image) ON vereniging_logos TO opencash;

CREATE FUNCTION admin_audit_records_logo() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    given admin_audit_reasons;
BEGIN
    PERFORM set_config('opencash.decision_notice', 'on', true);
    SELECT * INTO given FROM admin_audit_reasons WHERE record_id = NEW.id;
    PERFORM set_config('opencash.decision_notice', '', true);
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    UPDATE vereniging_logos
        SET decision = CASE NEW.action WHEN 'logo_approved' THEN 'approved' ELSE 'rejected' END,
            decided_at = now(), reason = given.reason
        WHERE id = NEW.logo_id AND vereniging_id = NEW.vereniging_id AND decision IS NULL;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'logo % of vereniging % waits for no decision', NEW.logo_id, NEW.vereniging_id
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.action = 'logo_rejected' THEN
        INSERT INTO decision_notices (vereniging_id, record_id, kind, reason)
            VALUES (NEW.vereniging_id, NEW.id, 'logo_rejected', given.reason);
    END IF;
    PERFORM set_config('opencash.vereniging_id', '', true);
    RETURN NULL;
END $$;
REVOKE ALL ON FUNCTION admin_audit_records_logo() FROM PUBLIC;
-- Deferred, so the reason the admin inserts after the record is there.
CREATE CONSTRAINT TRIGGER logo AFTER INSERT ON admin_audit_records DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW WHEN (NEW.action IN ('logo_approved', 'logo_rejected'))
    EXECUTE FUNCTION admin_audit_records_logo();

-- The sign-in list loads the approved logo of any vereniging, before anyone signs in.
CREATE POLICY approved_logo ON vereniging_logos FOR SELECT TO opencash_owner
    USING (current_setting('opencash.approved_logo', true) = 'on' AND decision = 'approved');

CREATE FUNCTION approved_logo_id(vereniging bigint) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    found bigint;
BEGIN
    PERFORM set_config('opencash.approved_logo', 'on', true);
    SELECT max(id) INTO found FROM vereniging_logos WHERE vereniging_id = vereniging AND decision = 'approved';
    PERFORM set_config('opencash.approved_logo', '', true);
    RETURN found;
END $$;
REVOKE ALL ON FUNCTION approved_logo_id(bigint) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION approved_logo_id(bigint) TO opencash;

-- The address of /logos/{vereniging}/{logo}, null while no logo is approved.
CREATE FUNCTION approved_logo_url(vereniging bigint) RETURNS text
    LANGUAGE sql SET search_path = public, pg_temp
    RETURN '/logos/' || vereniging || '/' || approved_logo_id(vereniging);
REVOKE ALL ON FUNCTION approved_logo_url(bigint) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION approved_logo_url(bigint) TO opencash;

CREATE FUNCTION approved_logo(vereniging bigint, logo bigint) RETURNS bytea
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    found bytea;
BEGIN
    IF logo IS DISTINCT FROM approved_logo_id(vereniging) THEN
        RETURN NULL;
    END IF;
    PERFORM set_config('opencash.approved_logo', 'on', true);
    SELECT image INTO found FROM vereniging_logos WHERE id = logo;
    PERFORM set_config('opencash.approved_logo', '', true);
    RETURN found;
END $$;
REVOKE ALL ON FUNCTION approved_logo(bigint, bigint) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION approved_logo(bigint, bigint) TO opencash;

CREATE POLICY admin_metadata ON vereniging_logos FOR SELECT TO opencash_owner
    USING (session_user = 'opencash_admin' AND decision IS NULL);
CREATE VIEW admin_logos WITH (security_barrier) AS
    SELECT l.id, l.vereniging_id, v.name, l.uploaded_at, l.image
    FROM vereniging_logos l JOIN verenigingen v ON v.id = l.vereniging_id
    WHERE l.decision IS NULL;
REVOKE ALL ON admin_logos FROM opencash;
GRANT SELECT ON admin_logos TO opencash_admin;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("vereniging_logos", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.binary("image");
            table.timestamp_tz("uploaded_at").use_current();
            table.text("decision").nullable();
            table.timestamp_tz("decided_at").nullable();
            table.text("reason").nullable();
            table.index(["vereniging_id"]);
            // A logo is re-encoded to a 256 px square WebP, far below this.
            table.check(
                "vereniging_logos_image_check",
                db::raw!("octet_length(image) BETWEEN 1 AND 1048576"),
            );
            table.check(
                "vereniging_logos_decision_check",
                db::raw!(
                    "(decision IS NULL OR decision IN ('approved', 'rejected'))
                     AND (decision IS NULL) = (decided_at IS NULL)
                     AND (coalesce(decision, '') = 'rejected') = (reason IS NOT NULL)"
                ),
            );
        })
        .await?;
    // The schema builder has no row-level security, policies, functions, triggers or views.
    tx.query(RULES).unprepared().await.map(drop)
}
