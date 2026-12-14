---
name: lean-comments-no-history
description: Comments are rare, short and describe only the code as it is; never history or the former design; a changed comment is rewritten whole
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A comment exists only when the code cannot say it: a citation, a
non-obvious why, a constraint. It never describes the old way or a
measurement history. When code changes, its comment is rewritten whole.

**Why:** the owner's hard rule across their repositories: "we need lean and
small comments ... only a comment if it really needs it because the code
should speak for itself".

**How to apply:** `.claude/rules/comments.md`; review every diff's comments
for history and length. The framework's own guidance agrees.
