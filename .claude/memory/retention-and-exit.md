---
name: retention-and-exit
description: OpenCash keeps each boekjaar 7 years after its end plus 1 export-only year, documents still current longer; leaving means 30 days read-only then deletion and key destruction (90 days after dissolution); inactivity makes a tenant dormant, never deleted early; nothing kept after deletion (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The bewaarplicht (BW 2:10 lid 3, AWR art. 52 lid 4, Wet OB 1968 art. 34a)
rests on the vereniging; OpenCash as processor deletes or returns at the
end (AVG art. 28 lid 3 onder g) and keeps its own schedule:

- An active vereniging: each boekjaar is kept 7 years after its end, then 1
  year as export only, then deleted at the end of the vereniging's
  boekjaar, with notices to the whole bestuur 3 months, 1 month and 1 week
  before.
- A document still current stays longer: its retention date is the latest
  of the boekjaar end plus 7, the end of the boekjaar in which its linked
  item (fixed asset, contract, open receivable or payable) closed plus 7,
  and for real estate of a btw-ondernemer the year of first use plus 9;
  then the export year (Belastingdienst "Hoelang moet u gegevens
  bewaren?").
- Leaving: 30 days read-only with download, the bestuur confirms it carries
  the bewaarplicht, then destruction of the tenant key and deletion;
  backups age out within 35 days. Dissolved per the KvK: the same with 90 days, for the
  bewaarder (BW 2:24).
- Inactive (no sign-in by any role holder): notices at 12 and 18 months, at
  24 months dormant (read-only, integrations off, a yearly notice); the
  schedule continues and inactivity never deletes early.
- Nothing is kept after deletion, not even totals: a total per commissie
  can be personal data (AVG art. 4 punt 1, recital 26).
- A person of the OpenCash team starts a deletion, never while a
  preservation order runs ([[justice-demands-and-legal-hold]]). An instruction to delete posted
  bookkeeping early is refused with an explanation (lawyer review).
- Deletion after the schedule and the dormancy notices are not built yet:
  the first boekjaar is due around 2034 (owner, 2026-12-15). Exit is built.
- The export is complete, addresses and IBANs included: after leaving it is
  the vereniging's only copy (owner, 2026-12-15).
- No setting keeps data 5 more years for a naheffing.

**Why:** owner, 2026-12-15 (decisions J3 to J8, A6).

**How to apply:** follow docs/ARCHITECTURE.md 4.11; never build a path that
keeps tenant data after the schedule or the exit flow ends, and never one
that deletes posted bookkeeping outside them. Related:
[[backups-two-hetzner-locations]], [[tenant-key-model-option-b]],
[[admin-never-reads-ledger]].
