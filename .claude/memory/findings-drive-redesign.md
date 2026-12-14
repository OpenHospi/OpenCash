---
name: findings-drive-redesign
description: A real scenario or test the design cannot handle is a design finding, never something to work around in a fixture or probe
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

When a test or a realistic scenario hits something the design cannot
express or gets wrong, that is a finding about the design. It is never
worked around with direct SQL, extra grants, a looser policy or a weakened
assertion.

**Why:** a workaround in a test hides the defect the test exists to find;
in bookkeeping that defect is a wrong number.

**How to apply:** file it as a linked issue and report it; the design is
rethought properly. Related: [[no-half-solutions]].
