---
name: hosting-hetzner-eu
description: OpenCash is hosted at Hetzner in the EU; the landing page and the app are one Laravel for Rust app (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash runs at Hetzner (EU). The landing page and the customer app are the
same Laravel for Rust application. Files go to S3-compatible object storage
(proposal in `docs/ARCHITECTURE.md`).

**Why:** owner decision, 2026-12-14: EU hosting for Dutch customers' data.

**How to apply:** no service outside the EU receives tenant data. Whether a
Hetzner load balancer can terminate post-quantum TLS is unverified
([[post-quantum-required]]). Backups go to two Hetzner
locations ([[backups-two-hetzner-locations]]).

Confirmed 2026-12-16 after a scan of 18 EU providers (`docs/research/hosting.md`): Hetzner, with PostgreSQL 18 self-run, because no managed PostgreSQL lets us set X25519MLKEM768 on the database connection. UpCloud is the runner-up if a managed database is ever wanted.
