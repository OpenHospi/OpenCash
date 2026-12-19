---
name: financial-year-and-board-periods
description: Each vereniging sets its own 12-month boekjaar start, asked at signup with no default (37 of 39 known boekjaren are not the calendar year); a bestuurswissel has no record of its own, it is Overdragen of the role accounts plus role changes, and a warning below two people; no bestuursperiode, checklist or old-board access (owner 2026-12-14, 2026-12-15, 2026-12-19)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

The statuten name the boekjaar; without such a clause it is the calendar
year (BW 2:10a). OpenCash assumes nothing: signup asks the start date, any
date is allowed, and the field starts empty with a hint. A boekjaar is
twelve months, with a shorter or longer first year or a transition year
when the statuten change. The bestuur does not change the boekjaar.

A bestuurswissel is kept as small as possible (owner, 2026-12-19, #853,
#1009): it has no record and no ALV date of its own. A new board mostly
takes over the same role accounts such as penningmeester@<vereniging>.nl,
so a wissel is Overdragen plus giving or ending roles, each in the audit
log; with Congressus a mapped group proposes the roles. Gebruikers en
rollen offers
"Overdragen aan een nieuwe persoon": a new name, the passkeys, recovery
codes, sessions and issuer link gone, and a fresh invitation to the same
address; the role stays. Below two people with the penningmeester or a
bestuur role, OpenCash warns and never blocks. There is no
bestuursperiode, handover report, wissel checklist or old-board access,
and no advisory-body role: the vereniging decides the rest itself.

**Why:** owner, 2026-12-14, 2026-12-15 and 2026-12-19. In the statuten
and minutes of 57 verenigingen, 37 of 39 known boekjaren were not the
calendar year (19 start in September). The owner found the earlier wissel
design too heavy and too prescriptive. BW 2:10 lid 2 asks for the balance and the staat van baten en lasten per boekjaar,
and Wet Vpb 1969 art. 7 lid 4 takes the boekjaar as the year.

**How to apply:** never assume 1 January or a calendar-year default; derive
every period, closing and report from the tenant's boekjaar; never add a
step to the wissel that the vereniging can decide for itself. See
docs/ARCHITECTURE.md 4.9. Related:
[[chart-of-accounts-rgs]], [[kostenplaatsen]],
[[people-decide-opencash-reminds]].
