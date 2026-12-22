// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// Both audit logs stay append-only through their triggers, row-level security and grants, without a
// hash chain, its anchors or its per-vereniging lock (owner, 2026-12-22, #1459). The hold and
// bezwaar functions read the newest record by id, which is the last one committed only where the
// record takes its id under its vereniging's lock. The bezwaar trigger locks its vereniging's row
// itself, so two bezwaren cannot start at once.
// NOTE: OWASP ASVS 5.0 16.4.2 ("cannot be modified"); BW 2:10 lid 3 and AWR art. 52 lid 4 ask for
// the records, kept seven years, and for no hash or anchor.
const UNCHAIN: &str = "
DROP FUNCTION audit_chain_check(jsonb);
DROP FUNCTION admin_audit_chain_check(jsonb);
DROP FUNCTION audited_verenigingen();
DROP FUNCTION departed_verenigingen(jsonb);
DROP POLICY audit_anchors ON admin_audit_records;
DROP POLICY audit_anchors ON verenigingen;

DROP TRIGGER chain ON audit_records;
DROP FUNCTION audit_records_chain();
DROP FUNCTION audit_hash(bytea, audit_records);
DROP TRIGGER chain ON admin_audit_records;
DROP FUNCTION admin_audit_records_chain();
DROP FUNCTION admin_audit_hash(bytea, admin_audit_records);

CREATE FUNCTION audit_records_rekey_only() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'the rekey user records only its own re-encryptions' USING ERRCODE = 'insufficient_privilege';
END $$;
CREATE TRIGGER rekey_only BEFORE INSERT ON audit_records FOR EACH ROW
    WHEN (session_user = 'opencash_rekey' AND (NEW.actor_id IS NOT NULL OR NEW.action <> 'fields_reencrypted'))
    EXECUTE FUNCTION audit_records_rekey_only();

REVOKE UPDATE, DELETE, TRUNCATE ON audit_records FROM opencash;

CREATE OR REPLACE FUNCTION vereniging_held(vereniging bigint) RETURNS boolean
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    RETURN coalesce((SELECT action = 'hold_started' FROM admin_audit_records
                      WHERE vereniging_id = vereniging AND action IN ('hold_started', 'hold_lifted')
                      ORDER BY id DESC LIMIT 1), false);

CREATE OR REPLACE FUNCTION objection_received_on(vereniging bigint) RETURNS date
    LANGUAGE sql STABLE SECURITY DEFINER SET search_path = public, pg_temp
    RETURN (SELECT received_on FROM admin_audit_records
             WHERE vereniging_id = vereniging
               AND action IN ('objection_received', 'objection_upheld', 'objection_dismissed')
             ORDER BY id DESC LIMIT 1);

CREATE OR REPLACE FUNCTION admin_audit_records_object() RETURNS trigger LANGUAGE plpgsql
    SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    today date := (now() AT TIME ZONE 'Europe/Amsterdam')::date;
    running boolean;
BEGIN
    PERFORM set_config('opencash.vereniging_id', NEW.vereniging_id::text, true);
    PERFORM FROM verenigingen WHERE id = NEW.vereniging_id FOR NO KEY UPDATE;
    running := coalesce((SELECT action = 'objection_received' FROM admin_audit_records
                          WHERE vereniging_id = NEW.vereniging_id AND id <> NEW.id
                            AND action IN ('objection_received', 'objection_upheld', 'objection_dismissed')
                          ORDER BY id DESC LIMIT 1), false);
    IF NEW.action = 'objection_received' THEN
        IF running THEN
            RAISE EXCEPTION 'a bezwaar of vereniging % runs already', NEW.vereniging_id USING ERRCODE = 'check_violation';
        ELSIF NEW.received_on > today OR NEW.received_on < (SELECT max(at AT TIME ZONE 'Europe/Amsterdam')::date
                FROM admin_audit_records WHERE vereniging_id = NEW.vereniging_id AND action = 'vereniging_rejected') THEN
            RAISE EXCEPTION 'a bezwaar is received after the rejection and not after today' USING ERRCODE = 'check_violation';
        END IF;
        PERFORM FROM verenigingen WHERE id = NEW.vereniging_id AND status = 'rejected';
    ELSIF NOT running THEN
        RAISE EXCEPTION 'no bezwaar of vereniging % runs', NEW.vereniging_id USING ERRCODE = 'check_violation';
    ELSIF NEW.action = 'objection_upheld' THEN
        UPDATE verenigingen SET status = 'active', leaves_on = NULL WHERE id = NEW.vereniging_id AND status = 'rejected';
    ELSE
        UPDATE verenigingen SET leaves_on = greatest(leaves_on, today - 1)
            WHERE id = NEW.vereniging_id AND status = 'rejected';
    END IF;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'vereniging % is unknown or not rejected', NEW.vereniging_id USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.action = 'objection_upheld' THEN
        INSERT INTO decision_notices (vereniging_id, record_id, kind) VALUES (NEW.vereniging_id, NEW.id, 'approved');
    END IF;
    PERFORM set_config('opencash.vereniging_id', '', true);
    RETURN NULL;
END $$;

CREATE OR REPLACE VIEW admin_verenigingen WITH (security_barrier) AS
    SELECT v.id, v.name, v.status,
        (SELECT count(*) FROM users u WHERE u.vereniging_id = v.id) AS users,
        (SELECT count(*) FROM journal_entries e WHERE e.vereniging_id = v.id) AS journal_entries,
        (SELECT count(*) FROM documents d WHERE d.vereniging_id = v.id) AS documents,
        (v.leaves_on IS NOT NULL OR v.liquidation_ended_on IS NOT NULL
            OR v.status = 'rejected' OR v.suspended_from IS NOT DISTINCT FROM 'rejected') AS leaving,
        s.submitted_at, coalesce(v.kvk_number, s.kvk_number) AS kvk_number, s.kvk_check, s.city,
        s.sign_in, s.email_domain, s.board_role, s.about, s.link,
        CASE WHEN k.outcome = 'passed' AND k.uploader_is_bestuurder THEN true
            WHEN s.vereniging_id IS NOT NULL THEN false END AS fast_lane,
        s.kind, s.btw_plichtig, s.duplicate_of, s.duplicate_on, d.name AS duplicate_name,
        coalesce((SELECT h.action = 'hold_started' FROM admin_audit_records h
                   WHERE h.vereniging_id = v.id AND h.action IN ('hold_started', 'hold_lifted')
                   ORDER BY h.id DESC LIMIT 1), false) AS held,
        k.outcome AS kvk_extract,
        (SELECT o.received_on FROM admin_audit_records o
          WHERE o.vereniging_id = v.id AND o.action IN ('objection_received', 'objection_upheld', 'objection_dismissed')
          ORDER BY o.id DESC LIMIT 1) AS objection_received_on,
        c.contact
    FROM verenigingen v LEFT JOIN signups s ON s.vereniging_id = v.id
        LEFT JOIN signup_contacts c ON c.vereniging_id = v.id
        LEFT JOIN verenigingen d ON d.id = s.duplicate_of
        LEFT JOIN kvk_extracts k ON k.vereniging_id = v.id;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // The schema builder has no trigger, function, policy, grant or view.
    tx.query(UNCHAIN).unprepared().await?;
    tx.schema()
        .alter("audit_records", |table| {
            table.drop_column(["seq", "hash"]);
            table.index(["vereniging_id", "id"]);
        })
        .await?;
    tx.schema()
        .alter("admin_audit_records", |table| {
            table.drop_column(["seq", "hash"]);
        })
        .await?;

    Ok(())
}
