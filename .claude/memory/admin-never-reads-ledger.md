---
name: admin-never-reads-ledger
description: The platform admin dashboard shows metadata only and can never read a tenant bookkeeping: own role and DB user, per-tenant envelope encryption, no support access (owner 2026-12-14, 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The platform admin dashboard shows metadata only (usage, status). It must never be able to read a tenant's bookkeeping: it is a
separate role with its own database user without rights on ledger tables,
tenant data is under per-tenant envelope encryption whose keys the admin
cannot use, and the OpenCash team has no support access
([[no-support-access]]).

**Why:** owner decision, 2026-12-14: customers trust OpenCash with their
books only if the operator cannot look.

**How to apply:** `.claude/rules/tenant-isolation-and-encryption.md`. Every
admin feature is reviewed against it by `security-reviewer`. Related:
[[tenant-key-model-option-b]].
