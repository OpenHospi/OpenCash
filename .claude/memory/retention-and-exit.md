---
name: retention-and-exit
description: OpenCash keeps each boekjaar 7 years after its end plus 1 export-only year, documents still current longer; one retention notice 3 months ahead worded "op of na <datum>"; leaving means an end date one bestuurslid sets, then 30 days read-only, then deletion by itself unless a hold, key first, the confirmation saying backups expire within 35 days; 90 days after the liquidation ends; one dormancy notice at 24 months; nothing kept after deletion (owner 2026-12-15, 2026-12-18)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

The bewaarplicht (BW 2:10 lid 3, AWR art. 52 lid 4; for onroerende zaken
of a btw-ondernemer Wet OB 1968 art. 34a) rests on the vereniging; OpenCash as processor deletes or returns at the
end (AVG art. 28 lid 3 onder g) and keeps its own schedule:

- An active vereniging: each boekjaar is kept 7 years after its end, then 1
  year as export only, then deleted at the end of the vereniging's
  boekjaar, with one notice to the whole bestuur 3 months before, worded
  "op of na <datum>"; the boekjaar stays visible until it is deleted
  (#759). With that wording a hold gives nothing away.
- A document still current stays longer: its retention date is the latest
  of the boekjaar end plus 7, the end of the boekjaar in which its linked
  item (fixed asset, contract, open receivable or payable) closed plus 7,
  and for real estate of a btw-ondernemer the year of first use plus 9;
  then the export year (Belastingdienst "Hoelang moet u gegevens
  bewaren?").
- Leaving (Data Act, Regulation (EU) 2023/2854, art. 25): one bestuurslid
  sets the end date and ticks that the vereniging carries the bewaarplicht;
  the bestuur and the rol-adres get a mail, and any bestuurslid can withdraw
  until the end date. Everything works until then; then 30 days read-only
  with download, then a scheduled job deletes by itself unless a hold is
  set, the tenant key first. The confirmation goes when the key is
  destroyed and says the backups, the OpenBao snapshot included, expire
  within 35 days (#759).
- Dissolved: the vereniging works on during the liquidation (BW 2:19 lid
  5); the 90 days for the vereffenaar or bewaarder (BW 2:24) start when the
  liquidation ends, never at dissolution.
- Inactive (no sign-in by any role holder): one notice at 24 months, when
  the Mollie token is revoked and the Congressus sync stops; no read-only
  state (#759); the schedule continues and inactivity never deletes early.
- Nothing is kept after deletion, not even totals: a total per kostenplaats
  can be personal data (AVG art. 4 punt 1, recital 26).
- Nothing is deleted while a preservation order runs
  ([[justice-demands-and-legal-hold]]); the stichting's bestuur records the
  hold on the admin chain. An instruction to delete posted
  bookkeeping early is suspended with an explanation and a pointer to
  leaving; data that must go (law, court, AP, or not needed for the books)
  is removed by hand while the booking stays (EDPB 07/2020 para. 149).
- Deletion after the schedule and the dormancy notice are built and tested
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
that deletes posted bookkeeping outside them, the by-hand removal aside.
[[simplest-rule-the-law-allows]] shaped the 2026-12-18 changes. Related:
[[backups-two-hetzner-locations]], [[tenant-key-model-option-b]],
[[admin-never-reads-ledger]].
