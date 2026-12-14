---
name: fiscal-scope
description: Fiscal scope is BTW, VPB and the jaarrekening only; loonheffingen, kansspelbelasting and ANBI are out of scope; tracking vrijwilligersvergoedingen is a later idea (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash covers BTW, VPB and the jaarrekening. It builds no payroll
(loonheffingen), no kansspelbelasting module and nothing for ANBI status.
A lottery at a gala is booked on an ordinary ledger account.

**Why:** owner, 2026-12-14: student and study associations almost never
employ staff, lotteries are incidental and small, and an ANBI serves the
general good (usually a stichting), which a vereniging that serves its
members rarely is.

**How to apply:** do not build rules for these taxes; the Wet LB 1964 is
vendored only for the vrijwilligersvergoeding limit. A small feature may
track vrijwilligersvergoedingen per person per year with a
warning at the legal maximum (verify the amount in the vendored source when
it is built). Related: [[reports-only-no-filing]], [[rules-as-code]].
