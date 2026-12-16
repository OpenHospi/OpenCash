-- SPDX-FileCopyrightText: OpenHospi
-- SPDX-License-Identifier: AGPL-3.0-only

-- Run once per PostgreSQL server by a superuser, before the first migration.
-- The application owns its tables, so every tenant table forces row-level
-- security on its owner. The admin role holds only what a migration grants it.
-- A development or CI server also runs ALTER ROLE opencash CREATEDB, so the
-- feature tests can create their databases; production does not.
CREATE ROLE opencash LOGIN NOSUPERUSER NOBYPASSRLS;
CREATE ROLE opencash_admin LOGIN NOSUPERUSER NOBYPASSRLS;
