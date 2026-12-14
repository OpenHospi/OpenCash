---
name: verenigingen-only
description: OpenCash is for verenigingen only (mainly studie- en studentenverenigingen), never stichtingen, BVs, other legal forms, ZZP or eenmanszaak; Dutch market only; whether verenigingen without KvK registration may join is open (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash is for verenigingen only, mainly studie- en studentenverenigingen.
It is not for stichtingen, BVs, NVs or any other legal form, and never for a
ZZP'er or an eenmanszaak. It serves the Dutch market only.

**Why:** owner decision, 2026-12-14: a stichting's bookkeeping differs (no
leden, no contributie), and the product is built around members,
contributions and commissies.

**How to apply:**

- Model members, contributies and commissies as first-class; never add a
  feature that only a stichting or a company needs, nor another country's
  rules.
- The free KvK endpoint cannot tell a vereniging from other legal entities;
  the vereniging check comes with the OpenKvK rechtsvorm later
  ([[kvk-check-provider]]). Until then, never claim the onboarding enforces
  "vereniging only".
- **Open question:** whether a vereniging without KvK registration
  (beperkte rechtsbevoegdheid) may join. Do not build either answer until
  the owner decides.

Related: [[target-audience-student-associations]], [[opencash-purpose]].
