---
name: workers-in-parallel
description: Run as many workers in parallel as the open work allows, each on disjoint files; no fixed cap (owner 2026-12-20)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Run as many workers in parallel as the open work allows; there is no fixed
cap (owner, 2026-12-20: "je mag wel meer dan 10 werkers hebben"). The
earlier cap of 10 is lifted.

**Why:** the owner wants the milestone done sooner and accepts the cost.

**How to apply:** give each worker disjoint files; work in one module goes
to one worker in sequence ([[pr-backlog-discipline]]). Start a worker only
for an issue no other worker or open PR covers.
