---
name: no-private-projects-in-repo
description: Never name, path or describe the owner's private projects (or any local filesystem path) in this public repository - not in docs, memory, rules, comments, commits or PRs (owner 2026-12-14)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash is public. The owner's private projects, and anything about them
(names, paths, contents, structure), never appear in it. Neither does any
local path such as a home directory.

**Why:** the owner, 2026-12-14, after a private project's path was written
into a memory file here: it exposes private work in a public repository.

**How to apply:** when code or ideas come from a private source, write only
the result here; describe its origin to the owner in chat, never in the tree.
Before a commit, grep the diff for home-directory paths. Related:
[[no-personal-data-in-requests]].
