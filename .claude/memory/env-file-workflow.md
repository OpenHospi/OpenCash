---
name: env-file-workflow
description: A session never reads or edits the local environment file; a change that adds, renames or retires a variable edits .env.example and the report names the variables the owner must set
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The deny rules in `.claude/settings.json` and `env_guard.sh` keep the local
environment files out of every session, so secrets never enter one.

**Why:** secrets in a session end up in transcripts and logs.

**How to apply:** a change that adds, renames or retires a variable edits
`.env.example` (names, empty or safe example values) and the report ends
with the variables the owner must add or remove locally. Never put the
literal environment file name in a shell command, a heredoc included: the
hook matches the command text and refuses it. Write such text with the
Write or Edit tool. When the owner runs the dev server on `main`, work in a
worktree.
