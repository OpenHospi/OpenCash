---
name: openbao-single-server
description: OpenBao is one instance on its own CAX11 server (FSN1, 10.0.0.3 on the private network, only the app server reaches it) that unseals itself with a static key held only there; only the owner has root there and holds the recovery key; the unseal key never goes into a backup; no Shamir, cluster or HSM plan; recorded ASVS 13.3.1 and 13.3.3 level 3 deviation (owner 2026-12-15, 2026-12-17, 2026-12-19)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

OpenBao runs as one instance on its own server, `opencash-openbao`, a CAX11
Arm server in Falkenstein (FSN1), apart from the app server (owner,
2026-12-19, #367; [[hosting-hetzner-eu]]). It listens only on `10.0.0.3:8200`
in the Hetzner private network `opencash`, over TLS 1.3 with X25519MLKEM768
first and a certificate under its own name-constrained CA, which the app
server trusts; the Hetzner firewall lets only SSH in, `ufw` lets only the app
server (`10.0.0.2`) reach port 8200. After a restart it unseals itself with a
static key that exists on that server only. Only the owner has root there,
initialises it and holds the recovery key and the offline copies of the
unseal key, in two places; a second person may follow (owner, 2026-12-15).
The app server takes a daily encrypted snapshot over the private network for
the backups; the unseal key never goes into one.

**Why:** owner, 2026-12-15: a cluster and key holders are far too complex for
a small team, and the service has to come back by itself. Owner, 2026-12-19:
OpenBao moves off the app's server before go-live, so root on the app server
or a copy of its disk no longer holds the database and the unseal key
together.

**How to apply:** never propose Shamir holders, a cluster or an HSM. Say the
residual risk plainly: whoever has root on the OpenBao server can reach the
keys (`docs/ARCHITECTURE.md` 4.1 and section 6). The server is built by
`deploy/hetzner/openbao/cloud-init.yaml`; the restore runbook is in
`docs/operations/openbao.md`. Related: [[tenant-key-model-option-b]],
[[backups-two-hetzner-locations]].
