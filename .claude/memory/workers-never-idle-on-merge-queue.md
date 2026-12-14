---
name: workers-never-idle-on-merge-queue
description: A worker whose PR waits on checks or a queue starts its next independent issue in a fresh worktree instead of waiting
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A worker never idles while its PR waits. It leaves a background wait
running, starts its next issue that touches none of the waiting PR's files
in a fresh worktree from `origin/main`, and returns when the wait fires.

**Why:** the owner saw workers waiting hours on CI.

**How to apply:** put it in every worker brief. Related:
[[workers-own-every-open-pr]].
