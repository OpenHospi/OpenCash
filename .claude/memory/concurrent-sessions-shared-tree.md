---
name: concurrent-sessions-shared-tree
description: Several sessions and agents may share this checkout: stage and commit explicit paths only, check the branch before committing, and give parallel agents worktrees
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The owner runs several Claude sessions in one checkout; at the bootstrap
five agents wrote to this tree at once.

**Why:** a shared index and HEAD race: another session's staged files ride
into your commit, or a branch switch lands under you.

**How to apply:** never stage everything with `-A` or commit with `-a`;
commit with an explicit pathspec (`git commit -F msg -- <paths>`) after
checking `git diff --cached --name-only` and `git branch --show-current`.
Parallel implementation agents get `isolation: "worktree"` or their own
worktree under `.claude/worktrees/`.
