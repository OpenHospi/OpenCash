---
name: chart-of-accounts-rgs
description: Accounts carry RGS codes that drive reports plus a decimal account number (one length per vereniging, default 4; rubriek 7 only inkoopwaarde); curated default for student associations of 86 accounts, about 73 on and the rest one click away (docs/research/default-chart-of-accounts.md, owner 2026-12-15); reservations are bestemmingsreserves, never costs; the penningmeester enables, adds, renames, renumbers, disables; the RGS short descriptions ship with the codes though RGS states no terms (owner 2026-12-14, 2026-12-21)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Each vereniging's chart of accounts is built on the Referentie Grootboekschema
(RGS): every account carries an RGS reference code, and the jaarrekening and
vpb reports run on that code. The vereniging picks its own number, name and
translations. A new vereniging starts from the curated default in
docs/research/default-chart-of-accounts.md: 86 accounts, 73 on and 13 one
click away (owner 2026-12-15, after the jaarverslagen of 11 verenigingen);
the penningmeester can enable any other RGS account, add own accounts under
an RGS code, rename and disable. A reservation the bestuur or ALV decides
is a bestemmingsreserve in equity (BW 2:373 lid 1), shown as
resultaatbestemming, never a cost line.

Every account also has a required number in the decimal system (first digit
is the rubriek): digits only, one length per vereniging (4, 5 or 6, default
4), unique per vereniging, changeable with an audit record; postings
reference the account, never the number. Rubriek 7 holds only inkoopwaarde
(bar, merchandise, books); all other costs go in 4 by nature, with the
kostenplaats as dimension. An imported per-commissie account maps to an
account by nature plus a kostenplaats, confirmed by the penningmeester.

**Why:** owner, 2026-12-14. RGS is the Dutch standard accountants know, and
reports keep working whatever a vereniging calls its accounts. Penningmeesters
work with decimal numbers (8000 Contributie); every Dutch package keeps such
a number next to the RGS code, and RGS allows it (research 2026-12-14).

**How to apply:** follow docs/ARCHITECTURE.md section 4.8. Never delete an
account with postings or change its RGS code after a closed year; the btw
rubriek comes from a btw code per line, the vpb onderneming split is a
per-account default overridable per line. The default list is reviewed by
the owner before it ships. RGS files stay cache only (no stated terms),
except the codes' short descriptions, which OpenCash ships and shows beside
each code (owner, 2026-12-21: "A. Toch tonen", #1396).
Related: [[rules-as-code]], [[kostenplaatsen]].
