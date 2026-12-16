---
name: db-migration
description: Creates a forward-only PostgreSQL migration in OpenCash with the Laravel for Rust CLI (laravel make:migration), writes it against the installed framework's docs with Transaction<'_>, adds the tenant-isolation pieces (tenant_id, row-level security, grants for the admin user), runs it on the local database, refreshes the schema dump and adds the tests. Use whenever a change needs a new table, column, index, constraint, policy or grant.
allowed-tools: Read, Grep, Glob, Edit, Write, Bash
argument-hint: "<what the migration does, e.g. create kostenplaats budgets>"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# /db-migration

Migrations are part of the application crate and run in order by
timestamp. A shipped migration is never edited: every change is a new,
forward-only migration (`.claude/rules/reliability.md`).

## Steps

1. **Read the framework first.** Load the `database-and-models` skill and
   read `database.md`, `migrations.md` and `models.md` from the installed
   `laravel-rust` docs
   (`node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs`).
   Laravel for Rust 0.3 renamed `AnyTransaction` and `AnyConnection` to
   `Transaction` and `Connection` (`upgrade.md`). Where the skill still
   shows the old names, the docs win.
2. **Generate the file** with the CLI, never by hand:
   `laravel make:migration <snake_case_description>`. It writes the
   timestamped file under `database/migrations/` and registers it.
3. **Write `up`** against `&mut Transaction<'_>`. There is no `down`
   rollback in production; the design moves forward.
4. **Tenant tables** (anything holding a vereniging's data,
   `.claude/rules/tenant-isolation-and-encryption.md`):
   - a `tenant_id` column, `NOT NULL`, with a foreign key and an index
     leading with it;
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
6. **Run it locally:** `laravel migrate` on the local database. Use `laravel
   migrate:fresh` (optionally `--seed`) only on a local development
   database. Never the production flag, never against a shared database;
   `block_dangerous.sh` refuses it.
7. **Refresh the schema dump** with `laravel schema:dump` so
   `database/schema/*.sql` matches. Never edit the dump by hand
   (`generated_file_guard.sh`).
8. **Tests** (`.claude/rules/testing.md`): a test that the migration applies
   on an empty database, negative tests that another tenant's rows are
   invisible with row-level security on, and a test that the admin database
   user cannot select from the new tenant table.
9. **Gates:** `cargo fmt --check`, `cargo clippy --all-targets -- -D
   warnings`, `cargo test`. Report the output.

## Never

- Never edit or reorder a shipped migration, never hand-name a migration
  file, and never give two parallel branches the same timestamp: generate
  each with the CLI in its own branch.
- Never put real data in a migration or seeder.
- Never weaken an isolation policy or a grant to make a test pass; that is a
  design finding (`.claude/memory/findings-drive-redesign.md`).
