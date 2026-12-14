---
name: workers-own-every-open-pr
description: Every worker drives every PR it opened to merge; the orchestrator checks every open PR after each merge and hand-back, a red main first
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A worker owns every PR it opened: arm auto-merge if off, fix a failing
check, merge `origin/main` on a conflict, re-run once on a GitHub outage.
The orchestrator lists every open PR after each merge and hand-back
(`gh pr list`, `gh pr checks`) and fixes what it finds; a red `main` comes
first.

**Why:** in a sibling repository `main` stayed red for days and PRs sat
unmerged until the owner noticed.

**How to apply:** put this rule in every worker brief.
