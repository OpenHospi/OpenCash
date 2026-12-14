---
name: toolchain-newest-stable
description: The Rust toolchain pins the newest stable release and the MSRV is the toolchain minus one minor; an MSRV is only raised
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

`rust-toolchain.toml` pins the newest stable Rust and `Cargo.toml`
`rust-version` is the toolchain minus one minor (1.100.1 and 1.99 at the
bootstrap). Both are rows in `docs/VERSIONS.md`.

**Why:** the owner's toolchain rule across their Rust repositories.

**How to apply:** check the newest stable release on
<https://blog.rust-lang.org/> before any toolchain decision; never lower the
MSRV. `versions_guard.sh` checks the pins agree.
