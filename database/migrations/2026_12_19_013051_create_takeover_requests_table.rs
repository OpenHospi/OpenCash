// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A takeover request is the fallback when no role holder of a vereniging is left or answers
// (#557, docs/ARCHITECTURE.md 4.3). The applicant's name and address are encrypted under the
// vereniging's key as `takeover_requests/<id>/name` and `/email`, and cleared once the request
// ends. A request exists only with a KvK extract that named the applicant as bestuurder, and
// keeps of it the time of its seal and its hash (#726).
const RULES: &str = "
ALTER TABLE takeover_requests ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON takeover_requests USING (vereniging_id = current_vereniging());
REVOKE DELETE ON takeover_requests FROM opencash;
CREATE UNIQUE INDEX takeover_requests_one_open ON takeover_requests (vereniging_id)
    WHERE objected_at IS NULL AND refused_at IS NULL AND invited_at IS NULL;

-- A request starts from a KvK number in use, before anyone is signed in, so the app finds its
-- vereniging through the owner; the id never leaves the server.
CREATE POLICY vereniging_of_kvk_number ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.vereniging_of_kvk_number', true) = 'on');

CREATE FUNCTION vereniging_of_kvk_number(number text) RETURNS bigint
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    found bigint;
BEGIN
    PERFORM set_config('opencash.vereniging_of_kvk_number', 'on', true);
    SELECT id INTO found FROM verenigingen WHERE kvk_number = number;
    PERFORM set_config('opencash.vereniging_of_kvk_number', '', true);
    RETURN found;
END $$;

REVOKE ALL ON FUNCTION vereniging_of_kvk_number(text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION vereniging_of_kvk_number(text) TO opencash;

-- The bestuur of the stichting approves or refuses a request as an admin audit record; these
-- triggers, run as the owner inside the vereniging's scope, mark the open request in the same
-- transaction. Approval waits for the 14 days to object; the app sends the invitation, so the
-- admin user holds no right on the request.
CREATE FUNCTION admin_audit_records_takeover() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    IF NEW.action = 'takeover_approved' THEN
        UPDATE takeover_requests SET approved_at = now()
            WHERE vereniging_id = NEW.vereniging_id AND objected_at IS NULL AND refused_at IS NULL
              AND approved_at IS NULL AND requested_at <= now() - interval '336 hours';
    ELSE
        UPDATE takeover_requests SET refused_at = now(), applicant_name = NULL, applicant_email = NULL
            WHERE vereniging_id = NEW.vereniging_id AND objected_at IS NULL AND refused_at IS NULL
              AND approved_at IS NULL;
    END IF;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'vereniging % has no takeover request open to %', NEW.vereniging_id, NEW.action
            USING ERRCODE = 'check_violation';
    END IF;
    PERFORM set_config('opencash.vereniging_id', '', true);
    RETURN NULL;
END $$;

CREATE TRIGGER takeover AFTER INSERT ON admin_audit_records
    FOR EACH ROW WHEN (NEW.action IN ('takeover_approved', 'takeover_refused'))
    EXECUTE FUNCTION admin_audit_records_takeover();
REVOKE ALL ON FUNCTION admin_audit_records_takeover() FROM PUBLIC;

-- The app finds the approved requests still to invite, as ids only, across every vereniging.
CREATE POLICY takeover_invitations_due ON takeover_requests FOR SELECT TO opencash_owner
    USING (current_setting('opencash.takeover_invitations_due', true) = 'on');

CREATE FUNCTION takeover_invitations_due() RETURNS TABLE (vereniging_id bigint, request_id bigint)
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.takeover_invitations_due', 'on', true);
    RETURN QUERY SELECT t.vereniging_id, t.id FROM takeover_requests t
        WHERE t.approved_at IS NOT NULL AND t.invited_at IS NULL ORDER BY t.id;
    PERFORM set_config('opencash.takeover_invitations_due', '', true);
END $$;

REVOKE ALL ON FUNCTION takeover_invitations_due() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION takeover_invitations_due() TO opencash;

-- The admin dashboard sees a request as metadata: no name, no address.
CREATE POLICY admin_metadata ON takeover_requests FOR SELECT TO opencash_owner
    USING (session_user = 'opencash_admin');
CREATE VIEW admin_takeover_requests WITH (security_barrier) AS
    SELECT id, vereniging_id, board_role, extract_signed_at, requested_at,
        requested_at + interval '336 hours' AS objections_end, objected_at, approved_at, refused_at,
        invited_at
    FROM takeover_requests;
REVOKE ALL ON admin_takeover_requests FROM opencash;
GRANT SELECT ON admin_takeover_requests TO opencash_admin;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("takeover_requests", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.binary("applicant_name").nullable();
            table.binary("applicant_email").nullable();
            table.string("board_role");
            table.timestamp_tz("extract_signed_at");
            table.string("extract_sha256");
            table.timestamp_tz("requested_at").use_current();
            table.timestamp_tz("objected_at").nullable();
            table.foreign_id("objected_by").nullable().references("users").null_on_delete();
            table.timestamp_tz("approved_at").nullable();
            table.timestamp_tz("refused_at").nullable();
            table.timestamp_tz("invited_at").nullable();
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            table.check(
                "takeover_requests_board_role_check",
                db::raw!("board_role IN ('voorzitter', 'secretaris', 'penningmeester', 'bestuurslid')"),
            );
            table.check(
                "takeover_requests_sha256_check",
                db::raw!("extract_sha256 ~ '^[0-9a-f]{{64}}$'"),
            );
            table.check(
                "takeover_requests_ended_check",
                db::raw!(
                    "num_nonnulls(objected_at, refused_at, approved_at) <= 1
                     AND (invited_at IS NULL OR approved_at IS NOT NULL)
                     AND (objected_by IS NULL OR objected_at IS NOT NULL)"
                ),
            );
            table.check(
                "takeover_requests_cleared_check",
                db::raw!(
                    "(applicant_name IS NULL) = (applicant_email IS NULL)
                     AND (objected_at IS NULL AND refused_at IS NULL AND invited_at IS NULL) = (applicant_name IS NOT NULL)"
                ),
            );
        })
        .await?;
    tx.schema()
        .alter("admin_audit_records", |table| {
            table.drop_check("admin_audit_records_action_check");
            table.check(
                "admin_audit_records_action_check",
                db::raw!(
                    "action IN ('signed_in', 'signed_out', 'vereniging_viewed', 'vereniging_suspended', 'suspension_lifted',
                                'hold_started', 'hold_lifted', 'notice_sent', 'key_deleted', 'vereniging_approved',
                                'question_asked', 'vereniging_rejected', 'takeover_approved', 'takeover_refused')"
                ),
            );
            // NOTE: decision on #557 (2026-12-18): only the stichting's bestuur lets a new bestuur in.
            table.check(
                "admin_audit_records_takeover_check",
                db::raw!(
                    "action NOT IN ('takeover_approved', 'takeover_refused') OR (role = 'bestuur' AND vereniging_id IS NOT NULL)"
                ),
            );
        })
        .await?;
    // The schema builder has no row-level security, policies, functions, triggers, partial
    // indexes or grants.
    tx.query(RULES).unprepared().await.map(drop)
}
