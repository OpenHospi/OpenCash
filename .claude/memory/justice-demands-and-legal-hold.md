---
name: justice-demands-and-legal-hold
description: Every justice demand is checked first and only what is compelled is given; no notice to the vereniging for a Dutch Sv 126nc to 126ni demand; a per-tenant legal hold blocks deletion and key destruction (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A legal contact of the stichting handles every demand: check form, legal
basis, rechter-commissaris authorisation and scope, then give only what is
compelled, and decrypt only under an order that compels it. A Dutch demand
under Sv 126nc to 126ni is kept secret from the vereniging (Sv 126bb lid 5);
under Regulation (EU) 2023/1543 the vereniging is told unless the authority
asks otherwise (art. 5 lid 7); otherwise it is told before processing. An
ML-DSA-signed register is readable only by the stichting bestuur. A legal
hold on a tenant blocks deletion and key destruction.

The owner is reconsidering the register (2026-12-15); see
`docs/ARCHITECTURE.md` section 7, question 1.

**Why:** owner, 2026-12-15; Sv 126ni and Regulation (EU) 2023/1543 art. 10
and 11 order data kept.

**How to apply:** `docs/ARCHITECTURE.md` 4.11 and 4.14. Every deletion path
checks the hold. The technical route for a compelled decryption is not
designed: build none. Related: [[retention-and-exit]], [[break-glass-rules]].
