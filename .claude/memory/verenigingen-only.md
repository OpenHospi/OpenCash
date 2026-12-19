---
name: verenigingen-only
description: OpenCash is for verenigingen only (mainly studie- en studentenverenigingen), never stichtingen, BVs, verenigingen van eigenaars, other legal forms, ZZP or eenmanszaak; Dutch market only; verenigingen without KvK registration may join without the check (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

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
  the optional signed KvK extract gives the rechtsvorm and a pass moves the
  signup up the queue ([[kvk-check-provider]]). The extract is optional, so
  never claim the onboarding enforces "vereniging only"; a person decides.
- **No vereniging van eigenaars** (owner, 2026-12-18, #726): an extract
  with that rechtsvorm does not pass; the signup goes to the normal review
  without the fast lane.
- **Without KvK:** a vereniging without KvK registration (beperkte
  rechtsbevoegdheid) may join, without the KvK check (owner, 2026-12-14).

Related: [[target-audience-student-associations]], [[opencash-purpose]].
