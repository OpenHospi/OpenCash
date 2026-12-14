---
name: efficiency-first-rust
description: Stable, fast and low on CPU, RAM and storage; idiomatic Rust without needless clones, allocations or forwarding layers
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The owner's bar: stable, fast, small on disk, low on CPU and RAM. Borrow
where lifetimes allow, no needless `clone` or `collect`, no per-request
allocation a reused buffer avoids, no functions that only forward.

**Why:** "because we use RUST we need to make sure that we do it as
efficient as possible".

**How to apply:** reviews look for copies on hot paths; a performance change
reports CPU, memory and storage beside latency. Correctness of the money
always comes first.
