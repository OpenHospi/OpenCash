---
name: verify-before-implementing-old-issues
description: Before building an older issue, check it against current main and the current sources; close what is done or obsolete with evidence
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Before an older issue goes to a worker, check that it is still open work
against `main` and the cited source; close what is done or obsolete with
the evidence on the issue, and build only what remains.

**Why:** the owner: "we should not just implement old things right?".

**How to apply:** a brief for an old issue starts with that check, and the
worker reports what it closed before it builds.
