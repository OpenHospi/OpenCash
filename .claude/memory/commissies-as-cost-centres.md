---
name: commissies-as-cost-centres
description: Commissies are cost centres (dimensions) in one ledger with per-year budgets and per-commissie roles; whether a commissie can have its own bank account is open (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A commissie is a cost centre (a dimension) in the tenant's one ledger, not a
separate administration, so the annual accounts stay one whole. Each
commissie has a budget per financial year and its own roles: a
commissie-penningmeester sees and posts only the own commissie. Whether a
commissie can hold its own bank account (which would make it a
sub-administration) is an open owner question.

**Why:** owner decision and `docs/ARCHITECTURE.md` 4.5, 2026-12-14.

**How to apply:** scope every commissie query and policy as
`.claude/rules/tenant-isolation-and-encryption.md` says. Do not model own
bank accounts per commissie until the owner answers.
