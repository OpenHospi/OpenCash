---
name: core-then-pilot
description: Build the core first (v0.1.0), then pilot with two or three verenigingen (v0.2.0), then the rest (v0.3.0); keep every design simple enough for a small volunteer team (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

v0.1.0 is the core: sign-in, a vereniging, its boekjaar, chart and
kostenplaatsen, and balanced encrypted bookings. v0.2.0 is a pilot with two or
three verenigingen, with no parallel bookkeeping required (#759; a monthly full
export is advised): bank statements,
declaraties, budgets, reports, a full export. v0.3.0 holds what waits for the
pilot: public signup, Mollie, the Congressus API, more banks, extra modules.

**Why:** the owner, 2026-12-15, found the design growing into a monster (a
three-server key cluster, support access, six signup limits) while no issue
covered the ledger itself.

**How to apply:** the milestones set the build order only, never the
quality: what is built is built as for production
([[production-from-the-start]]). Ask whether a few volunteers can run a part,
and leave out infrastructure nobody needs.
Never add infrastructure or a safeguard the owner did not ask for without
naming its cost. What the pilot teaches goes before what
`docs/ARCHITECTURE.md` says. Related: [[people-decide-opencash-reminds]], [[simplest-rule-the-law-allows]],
[[active-milestone-only]].
