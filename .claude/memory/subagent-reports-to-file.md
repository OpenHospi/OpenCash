---
name: subagent-reports-to-file
description: A subagent writes its long report to a file in its own scratch subfolder and replies with the path
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A research or review agent writes its full report to a named file under its
scratch subfolder and replies with the path; the orchestrator copies what
must last into the repository or onto the issue.

**Why:** a long final message gets truncated, and a finished agent cannot be
resumed; transcripts are not a durable store.

**How to apply:** every research brief ends with the file instruction;
verify the file exists before using it.
