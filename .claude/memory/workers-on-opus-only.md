---
name: workers-on-opus-only
description: Every subagent runs on Opus, research, planning and review included; never Fable, Sonnet or Haiku as a worker model
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Every worker is started with `model: 'opus'`.

**Why:** the owner: "always use opus" and "never ever use FABLE".

**How to apply:** set `model: 'opus'` on every spawn; the agent definitions
in `.claude/agents/` say `model: opus`. A task that seems to need more gets
a tighter brief, never a different model.
