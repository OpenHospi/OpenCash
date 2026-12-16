---
name: aspirant-penningmeester
description: The aspirant-penningmeester (treasurer-elect) is a read-only full-ledger role; reads everything the penningmeester reads, changes nothing, needs the full-ledger second factor; one role per user, any number of holders (owner 2026-12-16)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The aspirant-penningmeester (English "treasurer-elect") reads everything the
penningmeester reads: all bookkeeping, documents, reports and declaraties of
the vereniging. The role changes nothing: no booking, no approval, no
import, no settings, no invitations. It is a full-ledger role, so the
passkey or security-key second factor applies. Like every role it is one
role per user per vereniging; any number of people may hold it.

**Why:** owner decision, 2026-12-16.

**How to apply:** `RoleKind::AspirantPenningmeester` in `src/models/role.rs`;
the policies allow it `LedgerPolicy::view` and refuse every write, and the
roles `CHECK` on `may_book` refuses booking. `docs/ARCHITECTURE.md` 4.4 and
4.5, `.claude/rules/auth-security.md`, issue #57. Related:
[[kostenplaatsen]], [[sign-in-email-first]].
