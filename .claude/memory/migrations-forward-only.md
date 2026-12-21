---
name: migrations-forward-only
description: From v0.3.2 on, production is never rebuilt and OpenCash goes live for real verenigingen with v0.4.0; a migration that shipped in a release tag is never edited or renamed and every schema change is a new forward migration, enforced by scripts/checks/released-migrations.sh (owner 2026-12-21)
metadata:
  type: project
---
<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

From v0.3.2 on, the production database is kept and never rebuilt. A
migration that shipped in a release tag (`vX.Y.Z`) is never edited, renamed
or removed, and neither is a file it loads (the RGS data under
`database/rgs/`). Every schema change, a fix of a released migration
included, is a new forward migration made with `laravel make:migration`.
A migration that has not shipped yet may still be edited in its branch.
OpenCash is production for real verenigingen from v0.4.0 (owner,
2026-12-21, #1434): from then on the database is fixed for good.

**Why:** production runs v0.3.2 on a database rebuilt on 2026-12-21, and
the owner decided that day that the rebuild phase is over (owner,
2026-12-21). `migrate` tracks a migration by name only (laravel-rust 0.4
`migrations.md`, "Changing a migration that has run"), so an edited released
migration never runs on production, and the deploy script refuses a release
that edits one once the database holds data.

**How to apply:** `.claude/rules/laravel-rust.md` "Migrations" and the
`db-migration` skill. `scripts/checks/released-migrations.sh`, in the CI
guards job, fails a branch that changes or drops a file of the newest
release's migrations. A change that rewrites existing rows carries a test
that runs it on seeded rows. No schema dump is committed.
