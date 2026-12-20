---
name: hosting-hetzner-eu
description: OpenCash is hosted at Hetzner in the EU; the landing page and the app are one Laravel for Rust app; it runs on a CAX21 Arm app server with PostgreSQL and a CAX11 Arm OpenBao server, both in Falkenstein (FSN1) on one private network (owner 2026-12-14, 2026-12-17, 2026-12-19)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

OpenCash runs at Hetzner (EU). The landing page and the customer app are the
same Laravel for Rust application. Files go to S3-compatible object storage
(proposal in `docs/ARCHITECTURE.md`).

Two servers in Falkenstein (FSN1) run OpenCash, for OpenCash alone. The app
server `OpenCash`, a CAX21 (Arm64, 4 vCPU, 8 GB, 80 GB), holds the app
binary, `queue:work`, the scheduler, PostgreSQL and the backups (owner,
2026-12-17). The OpenBao server `opencash-openbao`, a CAX11 (Arm64, 2 vCPU,
4 GB, 40 GB), holds OpenBao alone (owner, 2026-12-19, #367;
[[openbao-single-server]]). They share the private network `opencash`
(`10.0.0.2` and `10.0.0.3`). Both are Arm, so the release build targets
`aarch64-unknown-linux-gnu` and one pinned OpenBao arm64 package serves.

**Why:** owner decision, 2026-12-14: EU hosting for Dutch customers' data.
Owner, 2026-12-17: one app server with its own database keeps the costs
low. Owner, 2026-12-19: OpenBao gets its own server before go-live.

**How to apply:** no service outside the EU receives tenant data. Whether a
Hetzner load balancer can terminate post-quantum TLS is unverified
([[post-quantum-required]]). Backups go to two Hetzner
locations ([[backups-two-hetzner-locations]]).

Confirmed 2026-12-16 after a scan of 18 EU providers (`docs/research/hosting.md`): Hetzner, with PostgreSQL 18 self-run, because no managed PostgreSQL lets us set X25519MLKEM768 on the database connection. UpCloud is the runner-up if a managed database is ever wanted.
