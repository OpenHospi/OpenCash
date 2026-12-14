---
name: no-stacked-prs
description: Never stack a PR on another open PR's branch; land one at a time, or let the top PR carry the stack and close every issue it delivers
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A PR branched from another open PR conflicts once the lower one lands with a
squash, and its issues may stay open.

**Why:** each such collision cost a dequeue, a re-run of CI and issues left
open in the sibling repositories.

**How to apply:** branch from `origin/main` only. When a stack exists, the
top PR carries one `Closes #N` per issue it delivers and the lower PRs are
closed; after any squash that carried other work, check every delivered
issue closed.
