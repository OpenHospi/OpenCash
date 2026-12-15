---
name: en-route-findings-always-filed
description: Every finding outside the task gets a tracker issue, and a tractable one is fixed in the same branch; filing is the record, never a parking lot
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Anything wrong found outside the task at hand (a stale claim, a missing
test, code in the wrong place) is filed as an issue. A finding whose fix is
tractable in the current branch is fixed there and closed by the same PR.

The one exception is a trivial slip in someone else's documentation that does
not affect OpenCash ([[file-upstream-reports]]; owner, 2026-12-15).

**Why:** unreported observations are lost work; the owner defers nothing.

**How to apply:** workers report findings with file:line evidence and a
proposed type and priority; the orchestrator files them. Check a negative
claim ("no API offers X") against the whole surface before filing it.
