---
name: migrations-rewritten-until-first-release
description: Until the first release an unreleased migration is edited in place and local databases are rebuilt with migrate:fresh, with no data migrations; after the first release migrations are forward only (owner 2026-12-16)
metadata:
  type: project
---
<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Before the first release, every database migration stays one clean set: one
migration per table or concern, edited in place, and every local database is
rebuilt with `laravel migrate:fresh`. No data migration for existing local
rows is kept. From the first release on, a migration on a release is never
edited or renamed; every change is a new forward migration.

**Why:** no deployed database depends on the files before a release (owner on
#193, 2026-12-16; done in #221).

**How to apply:** `.claude/rules/laravel-rust.md` "Migrations" and the
`db-migration` skill. No schema dump is committed until squashing is decided
(#192).
