---
name: break-glass-rules
description: Break-glass needs two bestuursleden, one only for a narrow scope when the statuten allow a bestuurder to act alone; fresh passkey over the consent hash, read-only, at most 72 hours, bestuur and kascommissie notified (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Support reads a tenant's books only with the consent of two bestuursleden.
One is enough for one document, one commissie or one boekjaar, when the
bestuur recorded that its statuten let one bestuurder act alone (BW 2:45
lid 2); the whole ledger always takes two (ASVS 5.0 2.3.5). Each approval is
a fresh passkey assertion over the hash of the consent record; the receipt
is ML-DSA. Read-only, at most 72 hours, revocable by any bestuurslid, the
bestuur and kascommissie notified, the access log visible to the
vereniging. With one bestuurslid: one approval plus a 24-hour wait and a
notice to the role address.

The owner is reconsidering these rules (2026-12-15): do not build them before
`docs/ARCHITECTURE.md` section 7, question 1 settles it.

**Why:** owner, 2026-12-15. The voorzitter has no extra rights, so no single
office approves.

**How to apply:** `docs/ARCHITECTURE.md` 4.1. Related:
[[admin-never-reads-ledger]], [[justice-demands-and-legal-hold]].
