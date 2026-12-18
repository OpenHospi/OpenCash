-- SPDX-FileCopyrightText: OpenHospi
-- SPDX-License-Identifier: MIT

-- Run once per PostgreSQL server by a superuser, before the first migration.
-- opencash_owner runs the migrations and owns the database, its tables and
-- its functions; the application connects as opencash, which reads and writes
-- rows only (database/migrations/*_grant_the_app_role.rs), so it can neither
-- disable a trigger nor drop a policy. Every tenant table forces row-level
-- security on its owner too. The admin role holds only what a migration
-- grants it. A development or CI server also runs
-- ALTER ROLE opencash_owner CREATEDB, so migrate and the feature tests can
-- create their databases; production creates its database once, as below.
CREATE ROLE opencash LOGIN NOSUPERUSER NOBYPASSRLS;
CREATE ROLE opencash_owner LOGIN NOSUPERUSER NOBYPASSRLS;
-- The feature tests connect as the owner, which builds their database, and
-- run each test as opencash (src/testing.rs). opencash is no member of the owner.
GRANT opencash TO opencash_owner;
CREATE ROLE opencash_admin LOGIN NOSUPERUSER NOBYPASSRLS;
-- Re-encrypts posted entries, linked documents, bank lines and declaraties under a new data key, and nothing else.
CREATE ROLE opencash_rekey LOGIN NOSUPERUSER NOBYPASSRLS;
-- Production, once: CREATE DATABASE opencash OWNER opencash_owner;
