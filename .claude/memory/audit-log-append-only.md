---
name: audit-log-append-only
description: The audit logs are append-only tables (trigger, row-level security, grants) without a hash chain, OpenBao anchors or a vanished-key check (owner 2026-12-22, #1459)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

`audit_records` and `admin_audit_records` are append-only: the app's user
has no `UPDATE`, `DELETE` or `TRUNCATE`, the admin's user only inserts
into its own log, and a trigger refuses a change or removal from every
user, the table owner included. There is no hash chain, no per-vereniging
chain lock, no anchor in OpenBao, no hourly walk and no check of a
departed vereniging's key (owner, 2026-12-22, #1459). This replaces the
tamper-evident chain (2026-12-14, 2026-12-15) and the anchors of #1410
(2026-12-21).

**Why:** BW 2:10 lid 3 and AWR art. 52 lid 4 ask for the records, kept
seven years, and ASVS 5.0 16.4.2 asks that logs cannot be modified, which
the database enforces. The chain only caught someone who can bypass the
trigger as the table owner, who can as well post a forged booking with a
valid record; the hourly walk grew without bound and the chain lock
serialised every audited write of a vereniging.

**How to apply:** never reintroduce a hash chain, anchor or periodic walk
of the audit log without a new owner decision; keep records ids-only so
personal data stays erasable; every change to financial data still writes
its record in the same transaction (`.claude/rules/reliability.md`).
