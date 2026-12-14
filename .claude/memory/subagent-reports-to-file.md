---
name: subagent-reports-to-file
description: A worker writes its long report to a file in its scratch subfolder; a read-only agent returns it and the orchestrator saves it
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A worker writes its full report to a named file under its scratch
subfolder and replies with the path. A read-only agent (no Write tool)
returns the report in its final message and the orchestrator saves it to
the scratch subfolder. Either way the orchestrator copies what must last
into the repository or onto the issue.

**Why:** a long final message gets truncated, and a finished agent cannot be
resumed; transcripts are not a durable store.

**How to apply:** every brief names the report file; verify it exists
before using it, and save a returned report before acting on it.
