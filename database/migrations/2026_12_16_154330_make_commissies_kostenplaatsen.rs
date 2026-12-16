// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

use laravel::db::Transaction;

// A commissie is a kostenplaats like any other and grants nobody a role. A role of a removed
// kind fails the new CHECK, so the migration stops instead of dropping someone's role.
const SQL: &str = "
ALTER TABLE commissies RENAME TO kostenplaatsen;
ALTER SEQUENCE commissies_id_seq RENAME TO kostenplaatsen_id_seq;
ALTER TABLE kostenplaatsen RENAME CONSTRAINT commissies_pkey TO kostenplaatsen_pkey;
ALTER TABLE kostenplaatsen RENAME CONSTRAINT commissies_vereniging_id_fkey TO kostenplaatsen_vereniging_id_fkey;
ALTER TABLE kostenplaatsen RENAME CONSTRAINT commissies_vereniging_id_id_key TO kostenplaatsen_vereniging_id_id_key;
ALTER TABLE kostenplaatsen RENAME CONSTRAINT commissies_id_not_null TO kostenplaatsen_id_not_null;
ALTER TABLE kostenplaatsen RENAME CONSTRAINT commissies_vereniging_id_not_null TO kostenplaatsen_vereniging_id_not_null;
ALTER TABLE kostenplaatsen RENAME CONSTRAINT commissies_name_not_null TO kostenplaatsen_name_not_null;
ALTER TABLE kostenplaatsen RENAME CONSTRAINT commissies_standard_not_null TO kostenplaatsen_standard_not_null;
ALTER INDEX commissies_standard RENAME TO kostenplaatsen_standard;
-- Only the overview shows a commissie apart; the flag grants no role, access or right.
ALTER TABLE kostenplaatsen ADD is_commissie boolean NOT NULL DEFAULT false;

ALTER TABLE accounts RENAME commissie_id TO kostenplaats_id;
ALTER TABLE accounts RENAME CONSTRAINT accounts_vereniging_id_commissie_id_fkey
    TO accounts_vereniging_id_kostenplaats_id_fkey;
ALTER TABLE journal_lines RENAME commissie_id TO kostenplaats_id;
ALTER TABLE journal_lines RENAME CONSTRAINT journal_lines_vereniging_id_commissie_id_fkey
    TO journal_lines_vereniging_id_kostenplaats_id_fkey;

DROP TRIGGER commissie ON journal_lines;
DROP FUNCTION journal_line_commissie();
CREATE FUNCTION journal_line_kostenplaats() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.kostenplaats_id IS NULL AND EXISTS (SELECT FROM accounts
        WHERE vereniging_id = NEW.vereniging_id AND id = NEW.account_id AND rgs_code LIKE 'W%') THEN
        NEW.kostenplaats_id := (SELECT id FROM kostenplaatsen WHERE vereniging_id = NEW.vereniging_id AND standard);
        IF NEW.kostenplaats_id IS NULL THEN
            RAISE EXCEPTION 'a line on a result account needs a kostenplaats'
                USING ERRCODE = 'check_violation', CONSTRAINT = 'result_kostenplaats';
        END IF;
    END IF;

    RETURN NEW;
END $$;
CREATE TRIGGER kostenplaats BEFORE INSERT ON journal_lines
    FOR EACH ROW EXECUTE FUNCTION journal_line_kostenplaats();

ALTER TABLE roles DROP CONSTRAINT roles_check;
ALTER TABLE roles DROP CONSTRAINT roles_vereniging_id_user_id_commissie_id_key;
ALTER TABLE roles DROP CONSTRAINT roles_vereniging_id_commissie_id_fkey;
ALTER TABLE roles DROP commissie_id;
ALTER TABLE roles DROP CONSTRAINT roles_kind_check;
ALTER TABLE roles ADD CONSTRAINT roles_kind_check CHECK (kind IN ('penningmeester', 'bestuur', 'kascommissie'));
-- One role per user in the vereniging keeps the bestuur out of the kascommissie (BW 2:48 lid 2).
ALTER TABLE roles ADD CONSTRAINT roles_vereniging_id_user_id_key UNIQUE (vereniging_id, user_id);
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(SQL).unprepared().await?;

    Ok(())
}
