---
name: worktrees-in-repo
description: Every git worktree lives at <repo>/.claude/worktrees/<name>, never as a sibling folder and never in the session scratchpad
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Every worktree lives inside the repository at `.claude/worktrees/<name>`,
which `.gitignore` excludes.

**Why:** the owner found worktrees scattered beside the repositories and
did not want it, more than once.

**How to apply:** `git worktree add .claude/worktrees/<name> -b
<type>/<slug> origin/main` from the repository root, and write that path in
every worker brief. Never commit from the main checkout. Remove it after
the merge ([[remove-worktrees-after-merge]]).
