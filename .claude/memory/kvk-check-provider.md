---
name: kvk-check-provider
description: The signup looks up the KvK number at free.bedrijfsdata.nl (Rechtspersoon and active only); after signup a bestuurslid may upload a signed KvK extract, verified against the Dutch trusted list, whose pass moves the signup up the queue; OpenKvK is dropped
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

At signup step 1 OpenCash looks up the KvK number with
`GET https://free.bedrijfsdata.nl/v1.1/kvk?kvk=…`, which returns `status`,
`found` and a list `kvk[]` of `{id, coc, vestiging, name, city, type,
active}` (shape known from use only); the check passes only when an item
with the given `coc` has `type == "Rechtspersoon"` and `active == 1`, and
any other shape goes to review. It gives no rechtsvorm and cannot tell a
vereniging from a stichting or a BV.

After signup any bestuurslid or the penningmeester of a pending vereniging
may upload a digitally sealed KvK extract (at most 90 days old). OpenCash
verifies the PAdES seal in memory against the vendored Dutch trusted list
(`crates/opencash-pades`), reads the KvK number and the rechtsvorm, keeps
only the result fields and never the PDF. A vereniging met volledige or
beperkte rechtsbevoegdheid passes and moves up the review queue; anything
else goes to normal review with one reason. OpenKvK is dropped.

**Why:** owner decisions, 2026-12-14 and 2026-12-18 (#726,
`docs/ARCHITECTURE.md` 4.3): an extract costs the vereniging an order at
the KvK and OpenCash nothing, and its seal proves the content.

**How to apply:** never treat a failed or unknown answer as a pass, and
never reject automatically. A vereniging without KvK registration may join
without the check (owner, 2026-12-14): onboarding offers "no KvK number" as
an explicit choice, and it never sees the extract card. Whether a
vereniging van eigenaars counts is an open owner question on #726; until
answered it is not a vereniging.
