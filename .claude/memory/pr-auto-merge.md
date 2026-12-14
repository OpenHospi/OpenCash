---
name: pr-auto-merge
description: Arm every pull request with gh pr merge <n> --auto the moment it opens, as its own command; never --admin; watch it until merged
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

After opening a pull request, arm it at once, as its own command:

```sh
gh pr merge <n> --auto
```

**Why:** the owner: "for PR's do not forget to trigger auto merge".

**How to apply:** never leave a PR waiting for a manual merge, and watch it
until it merges (`gh pr view <n> --json state,mergedAt`). Branch from
`origin/main` in a worktree ([[worktrees-in-repo]]), stage named paths only.
Never `--admin`. When a merge queue is enabled it sets the merge method; do
not pass `--squash` or `--delete-branch` then. Fix a conflicting branch with
a local merge or rebase, not `gh pr update-branch --rebase`, which strips a
commit signature.
