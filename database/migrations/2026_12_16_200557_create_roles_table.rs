// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// A role is a kind of the whole vereniging; a commissie grants none. The aspirant-penningmeester
// reads the whole ledger and changes nothing, so only the penningmeester and the bestuur may book.
// A revoked or changed role keeps its row with an end time, so the audit records that name it by
// id keep their meaning; an ended row never changes again.
// NOTE: PostgreSQL 18 documentation, CREATE TRIGGER: a constraint trigger that is initially
// immediate checks each statement, and a deletion of the whole vereniging may defer it to commit,
// where it passes once the vereniging is gone. The scope is set to the row's own vereniging, so
// the check holds after the request's scope ended.
const RULES: &str = "
CREATE UNIQUE INDEX roles_one_per_user ON roles (vereniging_id, user_id) WHERE ended_at IS NULL;

CREATE FUNCTION roles_ended_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    RAISE EXCEPTION 'role % has ended and never changes', OLD.id
        USING ERRCODE = 'integrity_constraint_violation', CONSTRAINT = 'roles_ended_kept';
END $$;
CREATE TRIGGER ended_kept BEFORE UPDATE ON roles
    FOR EACH ROW WHEN (OLD.ended_at IS NOT NULL) EXECUTE FUNCTION roles_ended_kept();

CREATE FUNCTION roles_penningmeester_kept() RETURNS trigger LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    scope text := current_setting('opencash.vereniging_id', true);
    kept boolean;
BEGIN
    PERFORM set_config('opencash.vereniging_id', OLD.vereniging_id::text, true);
    kept := EXISTS (
        SELECT FROM roles WHERE vereniging_id = OLD.vereniging_id AND kind = 'penningmeester' AND ended_at IS NULL
    ) OR NOT EXISTS (SELECT FROM verenigingen WHERE id = OLD.vereniging_id);
    PERFORM set_config('opencash.vereniging_id', coalesce(scope, ''), true);
    IF NOT kept THEN
        RAISE EXCEPTION 'vereniging % keeps at least one penningmeester', OLD.vereniging_id
            USING ERRCODE = 'check_violation', CONSTRAINT = 'roles_penningmeester_kept';
    END IF;

    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER penningmeester_kept AFTER UPDATE OR DELETE ON roles
    DEFERRABLE INITIALLY IMMEDIATE
    FOR EACH ROW WHEN (OLD.kind = 'penningmeester' AND OLD.ended_at IS NULL)
    EXECUTE FUNCTION roles_penningmeester_kept();

ALTER TABLE roles ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON roles USING (vereniging_id = current_vereniging());
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("user_id");
            table.text("kind");
            table.date("appointed_on").nullable();
            table.boolean("may_book").default(false);
            table.foreign_id("proposed_by").nullable();
            table.timestamp_tz("ended_at").nullable();
            table.big_integer("replaces").nullable();
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "proposed_by"])
                .references("users", ["vereniging_id", "id"]);
            table.unique(["vereniging_id", "id"]);
            table.check(
                "roles_kind_check",
                db::raw!("kind IN ('penningmeester', 'bestuur', 'kascommissie', 'aspirant_penningmeester')"),
            );
            table.check(
                "roles_appointed_on_check",
                db::raw!("(appointed_on IS NOT NULL) = (kind = 'kascommissie')"),
            );
            table.check(
                "roles_may_book_check",
                db::raw!("CASE kind WHEN 'penningmeester' THEN may_book WHEN 'bestuur' THEN true ELSE NOT may_book END"),
            );
            table.check(
                "roles_proposed_by_check",
                db::raw!("proposed_by IS NULL OR kind IN ('bestuur', 'aspirant_penningmeester')"),
            );
        })
        .await?;
    // The key a role's replacement points at exists only once the table does.
    tx.schema()
        .alter("roles", |table| {
            table
                .foreign(["vereniging_id", "replaces"])
                .references("roles", ["vereniging_id", "id"]);
        })
        .await?;
    // One active role per user keeps the bestuur out of the kascommissie (BW 2:48 lid 2). The
    // schema builder has no partial index, trigger or row-level security.
    tx.query(RULES).unprepared().await?;

    Ok(())
}
