---
name: db-migration
description: Creates or edits a PostgreSQL migration in OpenCash with the Laravel for Rust CLI (laravel make:migration), writes it against the installed framework's docs with Transaction<'_> and the schema builder, adds the tenant-isolation pieces (vereniging_id, row-level security, grants for the admin user), runs it on the local database and adds the tests. Use whenever a change needs a new table, column, index, constraint, policy or grant.
allowed-tools: Read, Grep, Glob, Edit, Write, Bash
argument-hint: "<what the migration does, e.g. create kostenplaats budgets>"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# /db-migration

Migrations are part of the application crate and run in order by
timestamp. A migration that shipped in a release is never edited, renamed
or removed; every change is a new, forward-only migration
(`.claude/rules/laravel-rust.md`, "Migrations").

## Steps

1. **Read the framework first.** Load the `database-and-models` skill and
   read `database.md`, `migrations.md` and `models.md` from the installed
   `laravel-rust` docs
   (`node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs`).
   Laravel for Rust 0.3 renamed `AnyTransaction` and `AnyConnection` to
   `Transaction` and `Connection` (`upgrade.md`). Where the skill still
   shows the old names, the docs win.
2. **Generate a new migration** for every change, a fix of a released one
   included. Only a migration that no release carries yet may be edited in
   its own branch. Generate the file with the CLI, never by hand, and always through the scratch services:
   `scripts/dev/with-scratch-services.sh <scratch dir> -- laravel
   make:migration <snake_case_description>`. The CLI boots the app, which
   stops at startup without the database URL, OpenBao and `APP_ENV` the
   wrapper sets. It writes the
   timestamped file under `database/migrations/`, which
   `laravel::db::migrations!` picks up. The CLI compiles the whole app
   first, so run it on a tree that compiles: generate the file before you
   change the Rust code that uses it, or after that code builds again.
3. **Write `migrate`** against `&mut Transaction<'_>` with the schema builder
   (`schema.md`): `text`, `binary`, `timestamp_tz` for every point in time,
   named `check`s with `db::raw!`. Raw SQL only for what the builder lacks
   (row-level security, policies, triggers, partial indexes, `NULLS NOT
   DISTINCT`, grants), each with a short why. A foreign key on the table's
   own unique key goes in an `alter` after the `create`. There is no `down`.
4. **Tenant tables** (anything holding a vereniging's data,
   `.claude/rules/tenant-isolation-and-encryption.md`):
   - a `vereniging_id` column, `NOT NULL`, `DEFAULT current_vereniging()`,
     with a foreign key, and an index or unique key leading with it;
   - row-level security enabled and forced, with a policy on the session's
     tenant setting, as the second lock behind the query scope;
   - no grant to the admin database user; a metadata table or view the admin
     may read gets an explicit `SELECT` grant on its columns only;
   - columns that hold encrypted values are `bytea` with the key id and
     algorithm stored beside them.
5. **Money and ledger columns** (`.claude/rules/reliability.md`): amounts as
   `bigint` cents or `numeric` with explicit scale, never `real` or `double
   precision`; balance and immutability enforced in the database as well as
   in Rust (a deferred constraint trigger for balanced entries, no `UPDATE`
   or `DELETE` on posted rows).
6. **Run it locally:** `laravel migrate`, or `laravel migrate:fresh`
   (optionally `--seed`) after editing an unshipped migration, only on a
   local development database. Never the production flag, never against a shared
   database; `block_dangerous.sh` refuses it. No schema dump is committed
   (`.claude/rules/laravel-rust.md`), so there is none to refresh.
7. **Tests** (`.claude/rules/testing.md`): a test that the migration applies
   on an empty database, negative tests that another tenant's rows are
   invisible with row-level security on, and a test that the admin database
   user cannot select from the new tenant table.
8. **Gates:** `cargo fmt --check`, `cargo clippy --all-targets -- -D
   warnings`, `cargo test`. Report the output.

## Never

- Never edit, rename, remove or reorder a migration that is on a release,
  or a file it loads (`scripts/checks/released-migrations.sh` fails CI), never hand-name a
  migration file, and never give two parallel branches the same timestamp: generate
  each with the CLI in its own branch.
- Never put real data in a migration or seeder.
- Never weaken an isolation policy or a grant to make a test pass; that is a
  design finding (`.claude/memory/findings-drive-redesign.md`).
