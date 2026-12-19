---
name: kostenplaatsen
description: A kostenplaats is a cost centre (dimension) in one ledger with a three-digit number, an Actief switch, per-year net budgets and optional numbered subkostenplaatsen; no role or access per kostenplaats; a commissie is a kostenplaats with the display-only flag "Is een commissie"; every member submits declaraties and the penningmeester sets account, kostenplaats and subkostenplaats (owner 2026-12-14, 2026-12-15, 2026-12-16)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

A kostenplaats is a cost centre (a dimension) in the tenant's one ledger,
not a separate administration, so the annual accounts stay one whole. Each
kostenplaats has a budget per financial year with two amounts, budgeted
income and budgeted costs, and OpenCash computes the balance; no budget per
account (owner, 2026-12-16). Budget versions are dated by the ALV and never
block a posting. The penningmeester may name a range of a hundred numbers
(100 Bestuurskosten), which reports show as a heading. Every result line carries a kostenplaats, default "Algemeen".

Each kostenplaats has a three-digit number (100 to 999), unique in the
vereniging, so people find it fast; it works like an account number: the
penningmeester may renumber and history follows the internal id. Algemeen
is 100 at signup. A subkostenplaats ("Sub cost centre" in English, the term
of e-Boekhouden; "activiteit" is not a bookkeeping term) is a name with a
two-digit number under any kostenplaats, one level deep, optional on a
line: "210 Borrel" and "210.01 Borrel november". Selects search on number
and name.

Kostenplaatsen and subkostenplaatsen have an "Actief" switch. An inactive
one leaves the booking selects, stays in every report and in the
comparison with earlier years, and can be made active again. Once a line
uses one it is never deleted, only deactivated. Renaming is always allowed
and history stays under it. Budgets stay per kostenplaats per boekjaar.
Algemeen cannot be deactivated.

OpenCash has no access per kostenplaats. A commissie is a kostenplaats like
any other: there are no commissie-penningmeester and commissielid roles.
The roles are penningmeester, bestuur, kascommissie, the read-only
aspirant-penningmeester ([[aspirant-penningmeester]]); an advisory body
gets no role of its own (owner 2026-12-19, #853). A kostenplaats has a checkbox "Is een commissie".
It is for display only: the dashboard and the UI show commissies as their
own blocks, and a click opens the kostenplaats with its subkostenplaatsen. It
grants no roles, no access and no rights.

All members may submit a declaratie; there is no setting and no choice for
the vereniging. The submitter does not pick a kostenplaats, a subkostenplaats or
a ledger account: a declaratie is the receipt, the amount, a description
and the IBAN. The penningmeester sets the account, kostenplaats and
subkostenplaats when approving and booking it.

A kostenplaats may have its own kas or bank account. That account is the
vereniging's, in its ledger, linked to the kostenplaats; a kostenplaats is
never a sub-administration.

**Why:** owner decisions 2026-12-14 and 2026-12-15 (cost centres, own kas
or bank account); owner 2026-12-16: per-commissie access is something no
vereniging uses, so a commissie is just a kostenplaats, and keeping
declaraties to the receipt keeps the control with the penningmeester;
owner 2026-12-16: the word subkostenplaats, the numbers and the Actief switch.

**How to apply:** scope every kostenplaats query to the vereniging as
`.claude/rules/tenant-isolation-and-encryption.md` says; never derive a
role, a policy or a filter from `is_commissie`. Model a kostenplaats account
as an ordinary account of the vereniging with a link to the kostenplaats
(`docs/ARCHITECTURE.md` 4.5). Related:
[[financial-year-and-board-periods]].
