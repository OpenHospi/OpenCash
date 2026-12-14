---
name: worker-wait-loops
description: Never poll with a pgrep -f whose pattern the loop contains; run long commands in the background; push a finished branch; stop a process by PID, never pkill
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

- Run a long command in the background and wait for its notification; never
  poll with `pgrep -f` on a string the loop itself contains.
- A polling loop (CI checks) sleeps at least 60 seconds between reads.
- Push a finished branch once the local gates pass; let CI run the rest.
- Stop a stuck process by its PID; never `pkill` or `killall`.

**Why:** loops that matched themselves ran for hours in a sibling
repository and held up the owner's machine.
