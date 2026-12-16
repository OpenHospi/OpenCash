---
name: worker-cap-ten
description: Up to 10 implementation workers may run at once, each on disjoint files
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Up to 10 implementation workers may run at once.

**Why:** the owner's cap across their repositories.

**How to apply:** give each worker disjoint files; work in one module goes
to one worker in sequence ([[pr-backlog-discipline]]). Long read-only
analysis agents count toward the 10.
