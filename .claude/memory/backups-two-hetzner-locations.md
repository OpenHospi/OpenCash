---
name: backups-two-hetzner-locations
description: Encrypted database backups go to two Hetzner locations, Germany and Helsinki (Finland); what is kept follows OpenCash's own retention schedule, and a deleted tenant's backups age out within 35 days after its key is destroyed (owner 2026-12-14, 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash's database backups are encrypted and kept in two Hetzner locations:
Germany and Helsinki (Finland). How long tenant data is kept follows
OpenCash's own retention schedule ([[retention-and-exit]]), not the
vereniging's bewaarplicht, which stays with the vereniging. When a tenant
is deleted, its key is destroyed first, so its encrypted fields in the
backups can no longer be read; plaintext amounts and dates stay readable
until the backups age out, within 35 days ([[encryption-scope]]).

**Why:** owner, 2026-12-14. Two locations of one EU provider keep a backup
when one data centre fails, without a second provider. Owner, 2026-12-15:
OpenCash keeps nothing for a vereniging that leaves.

**How to apply:** a backup holds the encrypted fields only as ciphertext under the
per-vereniging keys ([[tenant-key-model-option-b]]); the backup keys are not
the tenant keys. A scheduled job tests a restore every month and a person
rehearses one every quarter (owner, 2026-12-15). Related:
[[hosting-hetzner-eu]].
