---
name: recheck-blocked-issues
description: Blocked and upstream-report issues are re-checked against upstream on a cadence and the result is applied on the tracker; the open list never only grows
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Every open issue is re-checked against today's facts at least once per
release cycle: it is done now, names a still-live blocker, or is closed with
evidence (done, obsolete, duplicate, fixed upstream).

**Why:** an issue never revisited hides work that became doable.

**How to apply:** an audit applies its result directly (closes with
evidence, sets milestones, posts dated re-checks); only owner questions go
back as a list. A worker that files a blocked issue records the upstream
link that will show when it clears.
