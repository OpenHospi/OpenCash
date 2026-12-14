---
name: run-commands-yourself
description: Run every needed local command yourself (migrations, builds, installs, checks) instead of handing it to the owner; respect the permission system and the hooks
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Run the local commands a change needs (`laravel migrate`, `laravel
migrate:fresh` on the local database, `npm ci`, `cargo test`) and say what
you ran.

**Why:** the owner across their repositories: "you are allowed to run all the
cli commands ... so you are not waiting for me".

**How to apply:** the hard rules still hold: never read or edit an
environment file ([[env-file-workflow]]), never `migrate --force`, never
drop a shared database, never force-push `main`. If the permission system
blocks a command, say so plainly and never route around it.
