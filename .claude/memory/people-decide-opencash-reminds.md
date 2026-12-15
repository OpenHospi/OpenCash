---
name: people-decide-opencash-reminds
description: People decide, OpenCash reminds; OpenCash refuses only where the law or double entry requires it, everything else is a warning the user overrides with a reason, and checklists are ticked by people (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash refuses an action only where the law or double entry requires it:
an unbalanced entry, a change to a posted entry, a bestuurslid in the
kascommissie (BW 2:48 lid 2), a BSN for a vereniging that may not record
one. Everything else (a budget overrun, a late declaratie, a gap between
bank statements, a reconciliation difference, an unticked year-end item) is
a warning the user overrides with a reason that goes into the audit log.
Checklists (the wissel, the year end) are ticked by people; nothing closes
by itself, and the bestuur adds and removes items.

**Why:** owner, 2026-12-15, after reading the first designs as "te direct":
a student board knows its own situation and must stay in charge.

**How to apply:** before adding a refusal, name the law or the double-entry
rule that requires it; without one, build a warning with an override and a
recorded reason. See docs/ARCHITECTURE.md section 4. Related:
[[financial-year-and-board-periods]], [[requirements-are-draft]].
