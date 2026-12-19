---
name: hosting-hetzner-eu
description: OpenCash is hosted at Hetzner in the EU; the landing page and the app are one Laravel for Rust app; everything runs on one CAX21-class Arm server in Falkenstein (FSN1), also after go-live (owner 2026-12-14, 2026-12-17, 2026-12-19)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

OpenCash runs at Hetzner (EU). The landing page and the customer app are the
same Laravel for Rust application. Files go to S3-compatible object storage
(proposal in `docs/ARCHITECTURE.md`).

Everything runs on one server (owner, 2026-12-17, 2026-12-19): a CAX21-class
server (Arm64, 4 vCPU, 8 GB, 80 GB) in Falkenstein (FSN1), for OpenCash
alone, holds the app binary, `queue:work`,
the scheduler, PostgreSQL and OpenBao. The release build therefore targets
`aarch64-unknown-linux-gnu`. This stays so after go-live; OpenBao moves to its own server at a
moment the owner picks ([[openbao-single-server]], #367).

**Why:** owner decision, 2026-12-14: EU hosting for Dutch customers' data.
Owner, 2026-12-17 and 2026-12-19: one server keeps the costs low.

**How to apply:** no service outside the EU receives tenant data. Whether a
Hetzner load balancer can terminate post-quantum TLS is unverified
([[post-quantum-required]]). Backups go to two Hetzner
locations ([[backups-two-hetzner-locations]]).

Confirmed 2026-12-16 after a scan of 18 EU providers (`docs/research/hosting.md`): Hetzner, with PostgreSQL 18 self-run, because no managed PostgreSQL lets us set X25519MLKEM768 on the database connection. UpCloud is the runner-up if a managed database is ever wanted.
