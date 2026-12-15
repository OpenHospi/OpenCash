---
name: no-support-access
description: The OpenCash team has no path into a tenant bookkeeping, not even temporary or with consent; break-glass is not built; for support the penningmeester shares their own screen (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The OpenCash team has no path into a tenant's bookkeeping. Break-glass is not
built. For support the penningmeester shares their own screen.

**Why:** owner, 2026-12-15: simpler, and a promise without an exception.

**How to apply:** never design or build impersonation, a "view as" mode, a
support token or a consent flow (`docs/ARCHITECTURE.md` 4.1). The break-glass
text in `docs/research/tenant-data-protection.md` is superseded. Related:
[[admin-never-reads-ledger]].
