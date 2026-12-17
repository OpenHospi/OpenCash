---
name: backups-two-hetzner-locations
description: Encrypted backups go to a short-lived copy on the server's own disk in Falkenstein (FSN1) and the only off-host copy in Helsinki (HEL1) Object Storage, until a second bucket is added; per part (database dump, OpenBao storage without the unseal key), never as a whole-server backup or snapshot; retention follows OpenCash's own schedule, and a deleted tenant's backups age out within 35 days after its key is destroyed (owner 2026-12-14, 2026-12-15, 2026-12-17)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

OpenCash's backups are encrypted and kept in two places: a copy on the
server's own disk in Falkenstein (FSN1), for a fast restore with a short
retention, and the only off-host copy in a Hetzner Object Storage bucket in
Helsinki (HEL1). Until a second bucket is added, there is one off-host copy. They are made per part, an
encrypted database dump and the OpenBao storage without the unseal key.
Hetzner's whole-server Backups and snapshots stay off, because while the
app, PostgreSQL and OpenBao share one server such a copy holds the database,
the OpenBao storage and the unseal key together (owner, 2026-12-17). How long tenant data is kept follows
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
the tenant keys. A scheduled job tests a restore every month and
alerts on failure (owner, 2026-12-15). Related:
[[hosting-hetzner-eu]].
