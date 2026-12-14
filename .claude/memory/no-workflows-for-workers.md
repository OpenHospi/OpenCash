---
name: no-workflows-for-workers
description: Start workers with the Agent tool only, never the Workflow tool, because a workflow agent cannot be messaged
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Start every worker with the `Agent` tool (`model: 'opus'`, in the
background). Never fan workers out through the `Workflow` tool.

**Why:** a workflow agent takes no `SendMessage`, so a conflict or
correction cannot reach it.

**How to apply:** for parallel work, send several `Agent` calls in one
message, within [[worker-cap-ten]].
