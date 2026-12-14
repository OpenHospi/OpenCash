---
name: requirements-are-draft
description: The requirements are a draft still being gathered and docs/ARCHITECTURE.md is concept v0; never invent or complete a requirement, flag it and ask the owner
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash's requirements are still being gathered, and `docs/ARCHITECTURE.md`
is concept v0 with open questions. They are not the oracle.

**Why:** the owner, 2026-12-14. Building from an unsettled requirement bakes
an open question into code and tests.

**How to apply:**

- Never invent, complete or extend a requirement (a role, a threshold, a
  workflow, a legal form, a retention period the law does not fix). Flag
  it and ask the owner on the issue, with the `requirements` label.
- Engineering questions that the sources or the code settle are decided
  ([[decide-dont-ask]]); product questions are the owner's.
- An owner decision on an issue is newer than the documents.
- The law and the external specifications stay authoritative in their
  domain ([[official-specs-lead]]).
- Planning lives in GitHub milestones and issues only; no backlog files.
