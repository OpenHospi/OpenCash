---
name: worker-wait-loops
description: Never poll with a pgrep -f whose pattern the loop contains; every wait loop has a time limit; run long commands in the background; push a finished branch; stop a process by PID, never pkill
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

- Run a long command in the background and wait for its notification; never
  poll with `pgrep -f` on a string the loop itself contains.
- A polling loop (CI checks) sleeps at least 60 seconds between reads.
- Every wait loop has a time limit (`timeout 3600 bash -c 'until …'`) and
  also stops when the command it waits on exits, not only on the text it
  expects: a run that ends another way (a failed build, an empty output
  file) otherwise leaves the loop waiting forever.
- Push a finished branch once the local gates pass; let CI run the rest.
- Stop a stuck process by its PID; never `pkill` or `killall`.

**Why:** loops that matched themselves ran for hours in a sibling
repository and held up the owner's machine. On 2026-12-19 four loops of
finished workers still waited, up to 20 hours, for test text that never
came: one output held only a build, one stayed empty, one ended in FAILED.
