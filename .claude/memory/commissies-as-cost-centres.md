---
name: commissies-as-cost-centres
description: Commissies are cost centres (dimensions) in one ledger with per-year budgets and per-commissie roles; a commissie has no bank account of its own (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A commissie is a cost centre (a dimension) in the tenant's one ledger, not a
separate administration, so the annual accounts stay one whole. Each
commissie has a budget per financial year. The penningmeester of the
vereniging books everything and approves every declaratie; per commissie the
vereniging can let a commissie-penningmeester read the own budget and
postings and submit declaraties, never post. The vereniging chooses who may
submit declaraties (commissie-penningmeesters, commissieleden or all leden),
and a kascommissie reads one financial year read-only. "Penningmeester"
alone always means the vereniging's (docs/ARCHITECTURE.md 4.5). A commissie
has no bank account of its own and is never a sub-administration: every bank
account belongs to the vereniging (owner, 2026-12-14).

**Why:** owner decision and `docs/ARCHITECTURE.md` 4.5, 2026-12-14.

**How to apply:** scope every commissie query and policy as
`.claude/rules/tenant-isolation-and-encryption.md` says. A commissie never
has a bank account of its own.
