---
name: financial-year-and-board-periods
description: Each vereniging sets its own 12-month boekjaar start, asked at signup with no default (37 of 39 known boekjaren are not the calendar year); a bestuursperiode is its own period that may cross two boekjaren, with a handover report and the wissel checklist (owner 2026-12-14, 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The statuten name the boekjaar; without such a clause it is the calendar
year (BW 2:10a). OpenCash assumes nothing: signup asks the start date, any
date is allowed, and the field starts empty with a hint. A boekjaar is
twelve months, with a shorter or longer first year or a transition year
when the statuten change. A bestuursperiode is its own period with its own
overview and a handover report; it may cross two boekjaren. At a wissel
OpenCash shows a checklist that people tick (KvK, UBO, bank, eHerkenning,
alcoholvergunning, integrations and roles, contracts, address, handover),
filtered by the legal-form settings; nothing closes by itself. The old
board keeps read access to its own period until the current board removes
it.

**Why:** owner, 2026-12-14 and 2026-12-15. In the statuten and minutes of
57 verenigingen, 37 of 39 known boekjaren were not the calendar year (19
start in September) and 3 had a bestuursjaar crossing boekjaren. BW 2:10
lid 2 asks for the balance and the staat van baten en lasten per boekjaar,
and Wet Vpb 1969 art. 7 lid 4 takes the boekjaar as the year.

**How to apply:** never assume 1 January or a calendar-year default; derive
every period, closing and report from the tenant's boekjaar, and never tie
a bestuursperiode to one boekjaar. See docs/ARCHITECTURE.md 4.9. Related:
[[chart-of-accounts-rgs]], [[commissies-as-cost-centres]],
[[people-decide-opencash-reminds]].
