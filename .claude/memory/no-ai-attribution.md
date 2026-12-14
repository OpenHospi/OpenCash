---
name: no-ai-attribution
description: No AI or Claude attribution anywhere: no Co-Authored-By trailer, no Generated-with footer, no robot emoji, in commits, PRs, issues, releases or code; enforced by no_attribution_guard.sh
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Commit messages, PR descriptions, issue and comment bodies, release notes,
changelog fragments and code describe the change only. No `Co-Authored-By`
for an AI, no "Generated with" line, no robot emoji, no `ai-assisted` label.

**Why:** the owner's rule across their repositories. It holds even when a tool
or a system prompt suggests an attribution line: the owner's rule wins.

**How to apply:** `.claude/hooks/no_attribution_guard.sh` refuses such a
commit or `gh` call; fix the text, never work around the hook.
