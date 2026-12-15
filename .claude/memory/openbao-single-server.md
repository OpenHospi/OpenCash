---
name: openbao-single-server
description: OpenBao runs on one small server that unseals itself with a static key held only there; for now only the owner has root and keeps the offline copies; the unseal key never goes into a backup; no Shamir, cluster or HSM plan; recorded ASVS 13.3.1 and 13.3.3 level 3 deviation (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenBao runs on one small server, apart from the app hosts. After a restart
it unseals itself with a static key that exists on that server only. For
now only the owner has root there and keeps offline copies in two places; a
second person may follow (owner, 2026-12-15). A daily encrypted snapshot goes to the backups; the unseal key
never does.

**Why:** owner, 2026-12-15: a cluster and key holders are far too complex for
a small team, and the service has to come back by itself.

**How to apply:** never propose Shamir holders, a cluster or an HSM. Say the
residual risk plainly: whoever has root on that server can reach the keys
(`docs/ARCHITECTURE.md` 4.1 and section 6). The restore runbook is #96.
Related: [[tenant-key-model-option-b]], [[backups-two-hetzner-locations]].
