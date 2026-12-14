---
name: worker-scratch-subfolders
description: Each worker writes scratch files under its own subfolder of the session scratchpad, checks a file is its own before publishing it, and re-reads every PR body after setting it
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A worker writes scratch files (PR bodies, comments, reports) under
`<scratchpad>/<task>/`, never at the scratchpad root. A worktree never goes
in the scratchpad.

**Why:** a worker once published another worker's `pr1.md` from the shared
root as its PR body.

**How to apply:** before a `--body-file`, check the file is under your
subfolder and names your issue; after setting a PR body, re-read it and
confirm the `Closes #N` lines.
