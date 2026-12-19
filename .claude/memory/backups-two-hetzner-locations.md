---
name: backups-two-hetzner-locations
description: Encrypted backups go to a copy on the app server's own disk in Falkenstein (FSN1), only the newest set (owner 2026-12-19: 1 night on the server), and the only off-host copy in a Nuremberg (NBG1) Object Storage bucket, kept 35 days by a lifecycle rule, without Object Lock, until a second bucket is added; per part (database dump, an OpenBao snapshot the app server takes over the private network, never the unseal key), never as a whole-server backup or snapshot; retention follows OpenCash's own schedule, and a deleted tenant's backups age out within 35 days after its key is destroyed (owner 2026-12-14, 2026-12-15, 2026-12-17, 2026-12-19)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

OpenCash's backups are encrypted and kept in two Hetzner locations: a copy
on the app server's own disk in Falkenstein (FSN1), only the newest set,
for a fast restore (owner, 2026-12-19: 1 night on the server; the bucket
restores in minutes and the freed disk is room for the database), and the only off-host copy in a Hetzner Object Storage bucket in
Nuremberg (NBG1), kept 35 days by the bucket's lifecycle rule (HEL1 was not
available). Until a second bucket is added, there is one off-host copy. The
bucket has no Object Lock (cost risk, and a Hetzner key cannot be limited
to write-only), so the app server's bucket key can delete backups (#367).
They are made per part on the app server: an encrypted database dump and an
OpenBao snapshot it takes from the OpenBao server over the private network,
which holds the keys only under the unseal key; the unseal key stays on the
OpenBao server. Hetzner's whole-server Backups and snapshots stay off for
both servers, because a copy of the OpenBao server would hold its storage
and the unseal key together (owner, 2026-12-17, 2026-12-19). How long tenant data is kept follows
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
alerts on failure (owner, 2026-12-15). An hourly check alerts when the app
server's disk is fuller than 70% (owner, 2026-12-19). Related:
[[hosting-hetzner-eu]].
