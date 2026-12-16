---
name: kostenplaatsen
description: A kostenplaats is a cost centre (dimension) in one ledger with per-year net budgets and optional activiteiten; no role or access per kostenplaats; a commissie is a kostenplaats with the display-only flag "Is een commissie"; every member submits declaraties and the penningmeester sets account, kostenplaats and activiteit (owner 2026-12-14, 2026-12-15, 2026-12-16)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A kostenplaats is a cost centre (a dimension) in the tenant's one ledger,
not a separate administration, so the annual accounts stay one whole. Each
kostenplaats has a net budget per financial year (costs, income,
difference), in budget versions dated by the ALV, that never blocks a
posting. Every result line carries a kostenplaats, default "Algemeen". An
activiteit is a name under any kostenplaats ("Borrel → Borrel november").

OpenCash has no access per kostenplaats. A commissie is a kostenplaats like
any other: there are no commissie-penningmeester and commissielid roles.
The roles are penningmeester, bestuur, kascommissie and the optional
read-only advisory body. A kostenplaats has a checkbox "Is een commissie".
It is for display only: the dashboard and the UI show commissies as their
own blocks, and a click opens the kostenplaats with its activiteiten. It
grants no roles, no access and no rights.

All members may submit a declaratie; there is no setting and no choice for
the vereniging. The submitter does not pick a kostenplaats, an activiteit or
a ledger account: a declaratie is the receipt, the amount, a description
and the IBAN. The penningmeester sets the account, kostenplaats and
activiteit when approving and booking it.

A kostenplaats may have its own kas or bank account. That account is the
vereniging's, in its ledger, linked to the kostenplaats; a kostenplaats is
never a sub-administration.

**Why:** owner decisions 2026-12-14 and 2026-12-15 (cost centres, own kas
or bank account); owner 2026-12-16: per-commissie access is something no
vereniging uses, so a commissie is just a kostenplaats, and keeping
declaraties to the receipt keeps the control with the penningmeester.

**How to apply:** scope every kostenplaats query to the vereniging as
`.claude/rules/tenant-isolation-and-encryption.md` says; never derive a
role, a policy or a filter from `is_commissie`. Model a kostenplaats account
as an ordinary account of the vereniging with a link to the kostenplaats
(`docs/ARCHITECTURE.md` 4.5). Related:
[[financial-year-and-board-periods]].
