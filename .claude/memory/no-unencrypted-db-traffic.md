---
name: no-unencrypted-db-traffic
description: No shipped config, compose file or deployment connects to PostgreSQL without TLS and a verified server certificate
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Every database connection OpenCash ships uses TLS with the server verified
(`sslmode=verify-full` with a root certificate): deployment, compose files,
probes. A local development database may use a development CA.

**Why:** the owner rejected unencrypted database traffic across their
repositories; for bookkeeping it would also undercut
[[post-quantum-required]].

**How to apply:** a client that cannot verify a server certificate is a
defect to fix, never worked around with a non-verifying mode.
