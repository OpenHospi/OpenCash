---
name: commissies-as-cost-centres
description: Commissies are cost centres (dimensions) in one ledger with per-year net budgets and per-commissie roles; a commissie may have its own kas or bank account, which is still the vereniging's account linked to it (owner 2026-12-14, 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A commissie is a cost centre (a dimension) in the tenant's one ledger, not a
separate administration, so the annual accounts stay one whole. Each
commissie has a net budget per financial year (costs, income, difference),
in budget versions dated by the ALV, that never blocks a posting. Every
result line carries a commissie, default "Algemeen". The penningmeester of
the vereniging approves every declaratie; the bestuur decides who else may
book. Per commissie the vereniging can let a commissie-penningmeester read
the own budget and postings and submit declaraties, never post. The
vereniging chooses who may submit declaraties (commissie-penningmeesters,
commissieleden or all leden). "Penningmeester" alone always means the
vereniging's (docs/ARCHITECTURE.md 4.5).

A commissie may have its own kas or bank account. That account is the
vereniging's, in its ledger, linked to the commissie; a commissie is never
a sub-administration.

**Why:** owner decision, 2026-12-14; the own kas or bank account was
allowed on 2026-12-15 because verenigingen run commissie accounts in
practice.

**How to apply:** scope every commissie query and policy as
`.claude/rules/tenant-isolation-and-encryption.md` says. Model a commissie
account as an ordinary account of the vereniging with a link to the
commissie, never as a separate ledger. Related:
[[financial-year-and-board-periods]].
