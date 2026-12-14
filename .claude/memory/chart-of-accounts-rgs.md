---
name: chart-of-accounts-rgs
description: Every account carries an RGS reference code that drives the reports; a curated 50-80 account default for student associations; the penningmeester enables more RGS accounts, adds, renames and disables (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Each vereniging's chart of accounts is built on the Referentie Grootboekschema
(RGS): every account carries an RGS reference code, and the jaarrekening and
vpb reports run on that code. The vereniging picks its own number, name and
translations. A new vereniging starts from a curated default of 50 to 80
accounts for student and study associations; the penningmeester can enable any
other RGS account, add own accounts under an RGS code, rename and disable.

**Why:** owner, 2026-12-14. RGS is the Dutch standard accountants know, and
reports keep working whatever a vereniging calls its accounts.

**How to apply:** follow docs/ARCHITECTURE.md section 4.8. Never delete an
account with postings or change its RGS code after a closed year; the btw
rubriek comes from a btw code per line, the vpb onderneming split is a
per-account default overridable per line. The default list is reviewed by
the owner before it ships. RGS files stay cache only (no stated terms).
Related: [[rules-as-code]], [[commissies-as-cost-centres]].
