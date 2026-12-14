---
name: one-milestone-at-a-time
description: Every worker works the current release milestone until it is cut; an issue found en route goes in the current milestone and is fixed before the cut
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

All work pulls toward the current release milestone until it is empty and
cut. An issue filed while working goes in the current milestone and is
fixed before the next unit starts (the fix-first cadence).

**Why:** a release ships sooner when every worker pulls toward it.

**How to apply:** assign only issues of the open release milestone. An
issue that waits outside the repository moves to the next milestone with a
comment saying what it waits on ([[next-milestone-always]]).
