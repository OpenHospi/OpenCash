---
name: npm-caret-ranges-allowed
description: package.json may use caret ranges as the official Laravel scaffold does; package-lock.json and npm ci decide the installed version; wider ranges and tags stay refused (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

`package.json` carries either an exact version or a caret range on one
(`^3.11.0`). Wider ranges (`*`, `>=`, `x`), tags (`latest`) and URLs stay
refused by `versions_guard.sh`.

**Why:** owner, 2026-12-14: the caret ranges come from the official Laravel
for Rust scaffold and are allowed. The committed `package-lock.json`, installed
with `npm ci` in CI, already pins every installed version.

**How to apply:** keep the scaffold's carets; a new dependency may be added
either way, with its version checked live ([[verify-versions-live]]). Never
weaken the lockfile: it stays committed and CI never runs `npm install`.
