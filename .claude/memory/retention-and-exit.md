---
name: retention-and-exit
description: OpenCash keeps each boekjaar 7 years after its end plus 1 year with one notice, documents still current longer; leaving means an end date the vereniging picks, then 30 days read-only, then deletion with the key first and "deleted" only after the last backup; 90 days after the liquidation ends; early deletion is suspended, never refused; nothing kept after deletion (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

The bewaarplicht (BW 2:10 lid 3, AWR art. 52 lid 4; for onroerende zaken
of a btw-ondernemer Wet OB 1968 art. 34a) rests on the vereniging; OpenCash as processor deletes or returns at the
end (AVG art. 28 lid 3 onder g) and keeps its own schedule:

- An active vereniging: each boekjaar is kept 7 years after its end and 1
  year more, on every page until it goes, then deleted at the end of the
  vereniging's boekjaar, with one notice to the whole bestuur 3 months
  before, worded "op of na <datum>" (#759 decision 6).
- A document still current stays longer: its retention date is the latest
  of the boekjaar end plus 7, the end of the boekjaar in which its linked
  item (fixed asset, contract, open receivable or payable) closed plus 7,
  and for real estate of a btw-ondernemer the year of first use plus 9;
  then one year more (Belastingdienst "Hoelang moet u gegevens
  bewaren?").
- Leaving (Data Act, Regulation (EU) 2023/2854, art. 25): the bestuur picks
  its own end date and everything works until then; then 30 days read-only
  with download, the bestuur confirms it carries the bewaarplicht, then the
  tenant key is destroyed and the data deleted. The data counts as deleted
  only when the last backup, the OpenBao snapshot included, has expired
  (within 35 days); the confirmation goes out after that.
- Dissolved: the vereniging works on during the liquidation (BW 2:19 lid
  5); the 90 days for the vereffenaar or bewaarder (BW 2:24) start when the
  liquidation ends, never at dissolution.
- Inactive (no sign-in by any role holder for 24 months): one notice, the
  Mollie token revoked and the Congressus sync stopped, nothing read-only
  (#759 decision 5); the schedule continues and inactivity never deletes
  early.
- Nothing is kept after deletion, not even totals: a total per kostenplaats
  can be personal data (AVG art. 4 punt 1, recital 26).
- A person of the OpenCash team starts a deletion, never while a
  preservation order runs ([[justice-demands-and-legal-hold]]). An instruction to delete posted
  bookkeeping early is suspended with an explanation and a pointer to
  leaving; data that must go (law, court, AP, or not needed for the books)
  is removed by hand while the booking stays (EDPB 07/2020 para. 149).
- Deletion after the schedule and the dormancy notices are built and tested
  before real data goes in, although the first boekjaar is due around 2034
  ([[production-from-the-start]], owner 2026-12-18). Exit is built; the
  schedule is built (#602): a daily job, carried saldi in their own
  append-only table so later reports keep their figures, a hold the
  stichting's bestuur records on the admin chain.
- The export is complete, addresses and IBANs included: after leaving it is
  the vereniging's only copy (owner, 2026-12-15).
- No setting keeps data 5 more years for a naheffing.

**Why:** owner, 2026-12-15 (decisions J3 to J8, A6); the legal answers on #118.

**How to apply:** follow docs/ARCHITECTURE.md 4.11 and `docs/legal/verwerkersovereenkomst.md` art. 15 to 17; never build a path that
keeps tenant data after the schedule or the exit flow ends, and never one
that deletes posted bookkeeping outside them, the by-hand removal aside. Related:
[[backups-two-hetzner-locations]], [[tenant-key-model-option-b]],
[[admin-never-reads-ledger]].
