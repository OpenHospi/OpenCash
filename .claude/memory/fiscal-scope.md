---
name: fiscal-scope
description: Fiscal scope is BTW, VPB and the jaarrekening; no payroll, loonaangifte, kansspelbelasting or ANBI; a register of payments to people warns at the vrijwilligersregeling limits per calendar year and gives a UBD overview, reports only (owner 2026-12-14, 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash covers BTW, VPB and the jaarrekening. It builds no payroll, no
loonaangifte, no kansspelbelasting module and nothing for ANBI status. A
lottery at a gala is booked on an ordinary ledger account.

It does keep a register "Betalingen aan personen": payee, date, amount in
cents, the months covered, the kind (vrijwilligersvergoeding, vacatiegeld,
in natura, kostenvergoeding, aankoop voor de vereniging, invoice with or
without btw, loon from external payroll), optional hours and a per-year
"21 of ouder" flag, never a birth date unless the vereniging is
inhoudingsplichtig and needs the UBD overview, and never a BSN. It shows a
yearly overview per person per calendar year with that year's limits and
warns (not eligible, above a month or year limit, at 80% of the year
limit, hourly rate above the norm, limits unknown). Above a limit it
explains the next steps; it computes no loon and files nothing.

**Why:** owner, 2026-12-14: student and study associations almost never
employ staff, lotteries are incidental and small, and a vereniging is
rarely an ANBI. Owner, 2026-12-15: verenigingen do pay volunteers and board
members, and crossing a limit can make the whole allowance loon (Wet LB
1964 art. 2 lid 6 and 7).

**How to apply:** follow docs/ARCHITECTURE.md 6.1. Limits come from the
vendored Wet LB toestanden and Belastingdienst pages per calendar year,
from tax year 2024; a year whose limits are not published is "unknown",
never guessed. Related: [[reports-only-no-filing]], [[rules-as-code]].
