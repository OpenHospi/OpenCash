---
name: env-file-workflow
description: A session never reads or edits the local environment file but may run the app with it (dev and test keys only); a change that adds, renames or retires a variable edits .env.example and the report names the variables the owner must set
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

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

The owner's local environment file holds development and test-mode keys
only, never production keys (owner, 2026-12-19). A session may run the app
locally with it, so the app reads those keys against the providers' test
environments (Mollie test mode, for example). The session itself still
never reads, prints or copies a value.
