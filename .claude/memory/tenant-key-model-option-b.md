---
name: tenant-key-model-option-b
description: Tenant data protection is option B, not zero-knowledge - per-vereniging AES-256 data keys wrapped by a self-hosted OpenBao key service the app can use and admins cannot (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

OpenCash is **not** zero-knowledge. Each vereniging gets its own AES-256 data
keys (envelope encryption), wrapped by OpenBao at Hetzner, on the app's own
server until the pilot ends and on its own host after it
([[openbao-single-server]]). The
app runtime may unwrap them; the admin dashboard and operators hold no decrypt
right. There is no recovery key per vereniging (owner, 2026-12-15).

**Why:** owner decision 2026-12-14, on the recommendation in
`docs/research/tenant-data-protection.md`: zero-knowledge would block the
integrations that run with nobody signed in (Mollie webhooks and Connect
tokens, PSD2 sync, Congressus), and a lost key under zero-knowledge breaks the
7-year bewaarplicht (AWR art. 52, BW 2:10) while student boards change yearly. Owner,
2026-12-17: OpenBao stays, since Hetzner offers no KMS or HSM
(`docs/ARCHITECTURE.md` section 6, 13.3.1).

**How to apply:** design key handling, integrations and the admin dashboard on
this model. Still open: the admin dashboard detail and
confidential computing (`docs/ARCHITECTURE.md` section 7, question 1). Never
decide them in code. Related: [[encryption-scope]], [[openbao-single-server]],
[[no-support-access]], [[admin-never-reads-ledger]], [[post-quantum-required]].
