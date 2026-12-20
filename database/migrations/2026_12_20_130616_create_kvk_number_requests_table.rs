// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A vereniging that signed up without a KvK number asks for one once, while it has none. The request
// keeps what free.bedrijfsdata.nl said of the number; the number takes effect only when the OpenCash
// team approves it, as an admin record whose trigger, run as the owner inside the vereniging's
// scope, marks the request, sets the number and writes the notice the bestuur is mailed. One
// administration per KvK number holds at the request and again at the approval.
// NOTE: decision on #1205 (owner, 2026-12-20); docs/ARCHITECTURE.md 4.3; PostgreSQL 18
// documentation, CREATE VIEW (a view checks the privileges and row security policies of its owner).
const RULES: &str = "
ALTER TABLE kvk_number_requests ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON kvk_number_requests USING (vereniging_id = current_vereniging());
-- The app asks; only the team's decision, through the trigger below, marks a request.
REVOKE INSERT, UPDATE, DELETE ON kvk_number_requests FROM opencash;
GRANT INSERT (kvk_number, kvk_check, registered_name, registered_city, requested_by)
    ON kvk_number_requests TO opencash;

CREATE FUNCTION kvk_number_requests_ask() RETURNS trigger LANGUAGE plpgsql
    SET search_path = public, pg_temp AS $$
BEGIN
    IF EXISTS (SELECT FROM verenigingen WHERE id = NEW.vereniging_id AND kvk_number IS NOT NULL) THEN
        RAISE EXCEPTION 'vereniging % has a KvK number', NEW.vereniging_id USING ERRCODE = 'check_violation';
    END IF;
    IF kvk_number_in_use(NEW.kvk_number) THEN
        RAISE EXCEPTION 'the KvK number is in use' USING ERRCODE = 'unique_violation';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER ask BEFORE INSERT ON kvk_number_requests
    FOR EACH ROW EXECUTE FUNCTION kvk_number_requests_ask();

CREATE FUNCTION admin_audit_records_kvk_number() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    given admin_audit_reasons;
    number text;
BEGIN
    PERFORM set_config('opencash.decision_notice', 'on', true);
    SELECT * INTO given FROM admin_audit_reasons WHERE record_id = NEW.id;
    PERFORM set_config('opencash.decision_notice', '', true);
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    UPDATE kvk_number_requests
        SET decision = CASE NEW.action WHEN 'kvk_number_approved' THEN 'approved' ELSE 'rejected' END,
            decided_at = now(), reason = given.reason
        WHERE vereniging_id = NEW.vereniging_id AND decision IS NULL
        RETURNING kvk_number INTO number;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'vereniging % asks for no KvK number', NEW.vereniging_id USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.action = 'kvk_number_approved' THEN
        IF kvk_number_in_use(number) THEN
            RAISE EXCEPTION 'the KvK number is in use' USING ERRCODE = 'unique_violation';
        END IF;
        UPDATE verenigingen SET kvk_number = number WHERE id = NEW.vereniging_id AND kvk_number IS NULL;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'vereniging % has a KvK number', NEW.vereniging_id USING ERRCODE = 'check_violation';
        END IF;
    END IF;
    INSERT INTO decision_notices (vereniging_id, record_id, kind, reason)
        VALUES (NEW.vereniging_id, NEW.id,
            CASE NEW.action WHEN 'kvk_number_approved' THEN 'kvk_approved' ELSE 'kvk_rejected' END, given.reason);
    PERFORM set_config('opencash.vereniging_id', '', true);
    RETURN NULL;
END $$;
REVOKE ALL ON FUNCTION admin_audit_records_kvk_number() FROM PUBLIC;
-- Deferred, so the reason the admin inserts after the record is there.
CREATE CONSTRAINT TRIGGER kvk_number AFTER INSERT ON admin_audit_records DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW WHEN (NEW.action IN ('kvk_number_approved', 'kvk_number_rejected'))
    EXECUTE FUNCTION admin_audit_records_kvk_number();

-- The review reads the open requests with the vereniging's name, whether a passing signed KvK
-- extract of the requested number moves one up the queue, and whether another administration took
-- the number since, which the approval would refuse.
CREATE POLICY admin_metadata ON kvk_number_requests FOR SELECT TO opencash_owner
    USING (session_user = 'opencash_admin' AND decision IS NULL);
CREATE VIEW admin_kvk_number_requests WITH (security_barrier) AS
    SELECT r.id, r.vereniging_id, v.name, r.kvk_number, r.kvk_check, r.registered_name, r.registered_city,
        r.requested_at,
        coalesce(k.outcome = 'passed' AND k.uploader_is_bestuurder AND k.kvk_number = r.kvk_number, false)
            AS fast_lane,
        k.outcome AS kvk_extract,
        EXISTS (SELECT FROM verenigingen o WHERE o.kvk_number = r.kvk_number) AS in_use
    FROM kvk_number_requests r JOIN verenigingen v ON v.id = r.vereniging_id
        LEFT JOIN kvk_extracts k ON k.vereniging_id = r.vereniging_id
    WHERE r.decision IS NULL;
REVOKE ALL ON admin_kvk_number_requests FROM opencash;
GRANT SELECT ON admin_kvk_number_requests TO opencash_admin;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("kvk_number_requests", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.text("kvk_number");
            table.text("kvk_check");
            // The name and the place the lookup lists, shown beside the vereniging's own name.
            table.text("registered_name").nullable();
            table.text("registered_city").nullable();
            table.foreign_id("requested_by").references("users");
            table.timestamp_tz("requested_at").use_current();
            table.text("decision").nullable();
            table.timestamp_tz("decided_at").nullable();
            table.text("reason").nullable();
            table.check(
                "kvk_number_requests_kvk_number_check",
                db::raw!("kvk_number ~ '^[0-9]{{8}}$'"),
            );
            // A number the lookup does not find, or could not look up, never becomes a request.
            table.check(
                "kvk_number_requests_kvk_check_check",
                db::raw!("kvk_check IN ('passed', 'inactive', 'other_type')"),
            );
            table.check(
                "kvk_number_requests_decision_check",
                db::raw!(
                    "(decision IS NULL OR decision IN ('approved', 'rejected'))
                     AND (decision IS NULL) = (decided_at IS NULL)
                     AND (coalesce(decision, '') = 'rejected') = (reason IS NOT NULL)"
                ),
            );
        })
        .await?;
    tx.query(
        "CREATE UNIQUE INDEX kvk_number_requests_one_open ON kvk_number_requests (vereniging_id)
            WHERE decision IS NULL",
    )
    .unprepared()
    .await?;
    // The schema builder has no row-level security, policies, functions, triggers or views.
    tx.query(RULES).unprepared().await.map(drop)
}
