---
name: verify-versions-live
description: Verify every crate and npm version, and every claim about a tool's capabilities, against a live source before pinning or writing it down
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Before adding a dependency or naming a version, check the live source
(`cargo info`, `cargo add --dry-run`, `npm view`, the official docs); never
pin from memory. The same holds for a claim about what a tool or service
supports (does a load balancer do X25519MLKEM768, does a provider offer an
API).

**Why:** training data is wrong about versions and capabilities; the owner
corrected such claims more than once.

**How to apply:** instruct workers to do the same and to report the exact
versions pinned.
