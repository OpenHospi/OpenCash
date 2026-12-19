---
name: openbao-single-server
description: OpenBao is one instance that unseals itself with a static key held only on its server; it shares the app's one server, also after go-live (recorded deviation), and moves to its own at a moment the owner picks; only the owner has root and keeps the offline copies; the unseal key never goes into a backup; no Shamir, cluster or HSM plan; recorded ASVS 13.3.1 and 13.3.3 level 3 deviation (owner 2026-12-15, 2026-12-17, 2026-12-19)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

OpenBao runs as one instance. After a restart it unseals itself with a
static key that exists on its server only. For now only the owner has root
there and keeps offline copies in two places; a second person may follow
(owner, 2026-12-15). A daily encrypted snapshot goes to the backups; the
unseal key never does.

OpenBao runs on the app's one server, also after go-live (owner,
2026-12-17, 2026-12-19, [[hosting-hetzner-eu]]). That is a recorded deviation: root on
that host, or a copy of its disk, holds the database and the OpenBao storage
with its unseal key together. The mitigations: OpenBao listens on localhost
only and runs as its own system user, the only one that can read its storage
and the unseal key; Hetzner's whole-server Backups and snapshots stay off;
backups go per part, the database dump and the OpenBao storage without the
unseal key. OpenBao moves to its own small server at a moment the owner picks,
with no fixed trigger (#367).

**Why:** owner, 2026-12-15: a cluster and key holders are far too complex for
a small team, and the service has to come back by itself. Owner, 2026-12-17 and
2026-12-19: one server keeps the costs low.

**How to apply:** never propose Shamir holders, a cluster or an HSM. Say the
residual risk plainly: whoever has root on that server can reach the keys,
and while it is the app's server, the database too
(`docs/ARCHITECTURE.md` 4.1 and section 6). The restore runbook is #96.
Related: [[tenant-key-model-option-b]], [[backups-two-hetzner-locations]].
