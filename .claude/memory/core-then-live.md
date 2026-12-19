---
name: core-then-live
description: Build the core first (v0.1.0), then v0.2.0 and v0.3.0 as build order; no pilot, OpenCash goes live for every vereniging when every milestone is done; keep every design simple enough for a small volunteer team (owner 2026-12-15, 2026-12-19)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

v0.1.0 is the core: sign-in, a vereniging, its boekjaar, chart and
kostenplaatsen, and balanced encrypted bookings. v0.2.0 adds bank statements,
declaraties, budgets, reports, the kascommissie, a full export, signup with
the check, Mollie, the Congressus API, fixed assets and payments to people.
v0.3.0 holds what comes after, such as more banks (`docs/ARCHITECTURE.md` 4).
There is no pilot (owner, 2026-12-19; #129 closed as not planned): OpenCash
invites no vereniging ahead of time and goes live for everyone when every
milestone is done. The milestones set the build order before go-live.

**Why:** the owner, 2026-12-15, found the design growing into a monster (a
three-server key cluster, support access, six signup limits) while no issue
covered the ledger itself.

**How to apply:** the milestones set the build order only, never the
quality: what is built is built as for production
([[production-from-the-start]]). Ask whether a few volunteers can run a part,
and leave out infrastructure nobody needs.
Never add infrastructure or a safeguard the owner did not ask for without
naming its cost. Never plan work around a pilot or a test group of
verenigingen. Related: [[people-decide-opencash-reminds]],
[[simplest-rule-the-law-allows]], [[active-milestone-only]].
