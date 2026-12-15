---
name: justice-demands-and-legal-hold
description: Every justice demand is checked first and only what is compelled is given; no notice to the vereniging for a Dutch Sv 126nc to 126ni demand; a person starts every deletion and never during a preservation order; the software builds nothing for demands (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The bestuur of the stichting handles every demand with a one-page procedure
(#117): check form, legal
basis, rechter-commissaris authorisation and scope, then give only what is
compelled, and decrypt only under an order that compels it. A Dutch demand
under Sv 126nc to 126ni is kept secret from the vereniging (Sv 126bb lid 5);
under Regulation (EU) 2023/1543 the vereniging is told unless the authority
asks otherwise (art. 5 lid 7); otherwise it is told before processing. The
software holds no register of demands. A
person starts every deletion of a tenant, and not while a preservation order
runs.

**Why:** owner, 2026-12-15; Sv 126ni and Regulation (EU) 2023/1543 art. 10
and 11 order data kept.

**How to apply:** `docs/ARCHITECTURE.md` 4.11 and 4.14. Build nothing for
demands: no register, no decrypt function, no hold switch. Deletion that runs
by itself needs a hold first. Related: [[retention-and-exit]], [[no-support-access]].
