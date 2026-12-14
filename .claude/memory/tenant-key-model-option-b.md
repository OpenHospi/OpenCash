---
name: tenant-key-model-option-b
description: Tenant data protection is option B, not zero-knowledge - per-vereniging AES-256 data keys wrapped by a self-hosted OpenBao key service the app can use and admins cannot; break-glass only with board consent (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash is **not** zero-knowledge. Each vereniging gets its own AES-256 data
keys (envelope encryption), wrapped by OpenBao on separate Hetzner hosts. The
app runtime may unwrap them; the admin dashboard and operators hold no decrypt
right. Break-glass access needs consent signed by a board member (passkey), is
time-boxed and scoped, and shows in an access log the vereniging can see.

**Why:** owner decision 2026-12-14, on the recommendation in
`docs/research/tenant-data-protection.md`: zero-knowledge would block the
integrations that run with nobody signed in (Mollie webhooks and Connect
tokens, PSD2 sync, Congressus), and a lost key under zero-knowledge breaks the
7-year bewaarplicht (AWR art. 52, BW 2:10) while student boards change yearly.

**How to apply:** design key handling, integrations and the admin dashboard on
this model. The follow-up choices (key custodians and separation of duties,
Shamir now or HSM later, which fields are encrypted, break-glass rules, admin
dashboard detail, a recovery key per vereniging, law-enforcement policy, data
on exit) are still open: raise them on the issue, never decide them in code.
Related: [[admin-never-reads-ledger]], [[post-quantum-required]].
