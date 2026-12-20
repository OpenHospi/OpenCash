// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::Transaction;

// NOTE: docs/ARCHITECTURE.md 4.4 (owner, 2026-12-19; #812): "Inloggen via je vereniging" lists every
// approved vereniging with an issuer by its name and KvK plaats, across all verenigingen, so the
// function runs as the owner, whose policies show the rows only while the function's own setting
// is on, and returns those three columns alone. The KvK register is public, so the list names no
// person (AVG art. 4 onder 1).
// NOTE: PostgreSQL 18 documentation, CREATE FUNCTION (SECURITY DEFINER) and 5.9 "Row Security
// Policies".
const LIST: &str = "
CREATE POLICY sign_in_list ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.sign_in_list', true) = 'on');
CREATE POLICY sign_in_list ON issuers FOR SELECT TO opencash_owner
    USING (current_setting('opencash.sign_in_list', true) = 'on');
CREATE POLICY sign_in_list ON signups FOR SELECT TO opencash_owner
    USING (current_setting('opencash.sign_in_list', true) = 'on');

CREATE FUNCTION sign_in_verenigingen() RETURNS TABLE (id bigint, name text, city text)
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.sign_in_list', 'on', true);
    RETURN QUERY
        SELECT verenigingen.id, verenigingen.name, signups.city
        FROM verenigingen
        JOIN issuers ON issuers.vereniging_id = verenigingen.id
        LEFT JOIN signups ON signups.vereniging_id = verenigingen.id
        WHERE verenigingen.status = 'active' AND issuers.confirmed_at IS NOT NULL
        ORDER BY verenigingen.name, verenigingen.id;
    PERFORM set_config('opencash.sign_in_list', '', true);
END $$;

REVOKE ALL ON FUNCTION sign_in_verenigingen() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION sign_in_verenigingen() TO opencash;
";

// NOTE: docs/ARCHITECTURE.md 4.4 (owner, 2026-12-19; #812): the vereniging switcher lists the
// accounts of the signed-in address in other verenigingen, by the platform-wide blind index of the
// address the app already holds. It returns ids and the vereniging's name alone, and only accounts
// that can sign in: with a passkey or an issuer account.
const ACCOUNTS: &str = "
CREATE POLICY sign_in_accounts ON users FOR SELECT TO opencash_owner
    USING (current_setting('opencash.sign_in_accounts', true) = 'on');
CREATE POLICY sign_in_accounts ON verenigingen FOR SELECT TO opencash_owner
    USING (current_setting('opencash.sign_in_accounts', true) = 'on');
CREATE POLICY sign_in_accounts ON passkeys FOR SELECT TO opencash_owner
    USING (current_setting('opencash.sign_in_accounts', true) = 'on');

CREATE FUNCTION sign_in_accounts(address bytea) RETURNS TABLE (vereniging_id bigint, user_id bigint, name text)
    LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    PERFORM set_config('opencash.sign_in_accounts', 'on', true);
    RETURN QUERY
        SELECT users.vereniging_id, users.id, verenigingen.name
        FROM users
        JOIN verenigingen ON verenigingen.id = users.vereniging_id
        WHERE users.sign_in_index = address
          AND (users.issuer_subject_index IS NOT NULL
               OR EXISTS (SELECT FROM passkeys WHERE passkeys.user_id = users.id))
        ORDER BY verenigingen.name, users.vereniging_id;
    PERFORM set_config('opencash.sign_in_accounts', '', true);
END $$;

REVOKE ALL ON FUNCTION sign_in_accounts(bytea) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION sign_in_accounts(bytea) TO opencash;
";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(LIST).unprepared().await?;
    tx.query(ACCOUNTS).unprepared().await.map(drop)
}
