---
name: pr-backlog-discipline
description: Several open PRs are fine when each merges cleanly: parallel PRs touch disjoint files, nothing is stacked, every open PR is tracked to its merge
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Throughput is the merged count, not the opened count.

**Why:** in a sibling repository four workers produced 21 overlapping and
stacked PRs in a few hours, and the owner called it "migration hell".

**How to apply:** parallel PRs touch disjoint files; two issues in one
module go to one worker in sequence. Verify each PR as it opens
(`gh pr view <n> --json closingIssuesReferences`). Fix conflicting or red
PRs before new work. Migration files in parallel branches get distinct
timestamps from `laravel make:migration`.
