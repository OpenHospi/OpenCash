---
name: remove-worktrees-after-merge
description: Remove a worktree, its local branch and its build output as soon as its PR merges; never one whose worker is still running
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Remove a worktree under `.claude/worktrees/` and its local branch as soon as
the PR carrying its work merges, and `git fetch --prune`.

**Why:** leftover worktrees and their `target/` and `node_modules/` filled
the owner's disk.

**How to apply:** check it holds no uncommitted or unpushed work and its
worker has handed back; delete its `target/` and `node_modules/`, then
`git worktree remove .claude/worktrees/<name>` and `git branch -D <branch>`.
Never loop over `.claude/worktrees/*`; a dirty worktree is reported, never
deleted.
