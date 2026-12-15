---
name: openbao-single-server
description: OpenBao runs on one server apart from the app, never a cluster (too complex for the team); how it unseals after a restart is open, two of three holders by hand or a key on the server; ASVS 13.3.1 and 13.3.3 level 3 deviations recorded, HSM route in #96 (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenBao runs on one Hetzner server, apart from the app hosts. How it unseals
after a restart is open with the owner: two of three key holders by hand, or
automatically with a key on that server.

**Why:** owner, 2026-12-15: a 3-node cluster is far too complex.

**How to apply:** never propose or build a cluster. Never pick the unseal
method in code. While OpenBao is down or sealed, the app fails closed with a
clear message. The ASVS 5.0 level 3 deviations are in `docs/ARCHITECTURE.md`
section 6; the runbook and the HSM route are in #96. Related:
[[tenant-key-model-option-b]].
