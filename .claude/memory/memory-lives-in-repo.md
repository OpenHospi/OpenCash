---
name: memory-lives-in-repo
description: Every learning is a tracked file in .claude/memory/ with an index line in MEMORY.md, never a per-user note
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Memories live in this directory, committed, one fact per file, with an
entry in `MEMORY.md`.

**Why:** the owner's standing rule across their repositories: a per-user note
is invisible to the next session on another machine.

**How to apply:** write the file here with the front matter and SPDX header
of its siblings, add its index line, and commit it with the change that
taught it.
