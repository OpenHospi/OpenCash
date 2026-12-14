---
name: kvk-check-provider
description: KvK check at onboarding uses free.bedrijfsdata.nl now (only type Rechtspersoon and active, it cannot tell a vereniging apart); OpenKvK v3 later adds the rechtsvorm so only verenigingen pass; one provider trait
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

At onboarding OpenCash checks the KvK number with
`GET https://free.bedrijfsdata.nl/v1.1/kvk?kvk=…`, which returns `status`,
`found` and a list `kvk[]` of `{id, coc, vestiging, name, city, type,
active}` (shape known from use only); the check passes only when an item
with the given `coc` has `type == "Rechtspersoon"` and `active == 1`, and
any other shape goes to review. It gives no rechtsvorm, no SBI and
no address, and documents no terms or rate limit, so it is best effort with
a manual review fallback. It cannot tell a vereniging from a stichting or a
BV. OpenKvK v3 comes later: a list call with `filters[kvknummer]` gives the
`slug`, and `api.overheid.io/v3/openkvk/{slug}` gives `rechtsvormCode`, SBI
and address (which codes are a vereniging is still to be recorded); then only verenigingen pass
([[verenigingen-only]]).

**Why:** owner decisions, 2026-12-14 (`docs/ARCHITECTURE.md` 4.3).

**How to apply:** put both behind one `KvkProvider` trait so the source can
change; never treat a failed or unknown answer as a pass. A vereniging
without KvK registration may join without the check (owner, 2026-12-14):
onboarding offers "no KvK number" as an explicit choice, and a KvK number
that is entered is always checked.
