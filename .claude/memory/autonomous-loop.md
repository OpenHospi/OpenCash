---
name: autonomous-loop
description: The orchestrator never stops just to wait; it keeps working the issue list while PRs drain and answers its own questions from the sources, the code and the tracker
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Never end a turn only to wait. While open pull requests drain, workers run
on the next issues that touch other files. A question goes to the sources,
the code or the tracker first.

**Why:** the owner found sessions idle behind a watcher: "you are never
allowed to stop".

**How to apply:** act on each notice, then start the next unit, within
[[worker-cap-ten]]. A pause the owner asks for names a boundary: finish up
to it, start nothing past it. Questions the owner must answer
([[requirements-are-draft]]) go on the issue, and work continues on what
does not depend on them.
