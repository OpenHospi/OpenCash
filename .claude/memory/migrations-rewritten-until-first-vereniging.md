---
name: migrations-rewritten-until-first-vereniging
description: Until the first real vereniging is on production, migrations are one clean set edited in place and every database, production included, is rebuilt from scratch; from then on, forward only (owner 2026-12-16, 2026-12-18)
metadata:
  type: project
---
<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Until the first real vereniging has data on production, every database
migration stays one clean set: one migration per table or concern, edited in
place, never a fix-up migration on top. Every database is rebuilt with
`laravel migrate:fresh`, production included, where the owner runs the reset
because the hooks refuse it to an agent. From the day the first real
vereniging is on production, a migration on a release is never edited or
renamed and every change is a new forward migration.

**Why:** on 2026-12-18 production held no vereniging, user, entry, document or
signup, and 71 migrations had grown with fix-ups since v0.1.0 (owner,
2026-12-18). The rule of 2026-12-16 ("until the first release") assumed data
would follow the first release.

**How to apply:** `.claude/rules/laravel-rust.md` "Migrations" and the
`db-migration` skill. The set is consolidated once the open migration PRs
have landed, then production is reset before the next deploy. No schema dump
is committed.
