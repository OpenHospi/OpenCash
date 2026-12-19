---
name: active-milestone-only
description: Every workable issue goes into the release milestone being worked now; a far milestone only holds work blocked on another release or upstream
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

An issue that can be worked goes into the milestone of the release in
progress, never a later one. A far milestone holds only work that waits on
upstream (`blocked-upstream`) or another release. The exception is v0.3.0
(owner, 2026-12-15): it holds the last part of the build order before go-live
([[core-then-live]]).

**Why:** issues filed into a later milestone drift and are never finished.

**How to apply:** pick the active milestone at filing. Related:
[[one-milestone-at-a-time]], [[next-milestone-always]].
