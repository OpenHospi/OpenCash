<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: Nederlandse Taxonomie and Referentie Grootboekschema (cache only)

Fetched by `scripts/vendor/sbr-nt.sh` into the git-ignored `.vendor-cache/sbr-nt/`.
**No copy may be committed**: this file is the only part of the corpus in
the tree, and `scripts/checks/versions.sh` fails when a copy reaches it.

- Source: <https://www.sbr-nl.nl/werken-met-sbr/taxonomie/documentatie-nederlandse-taxonomie>
  (choose "NT21 SBR" or "NT20 SBR"), the same files the publisher serves
  unpacked at <https://www.nltaxonomie.nl/>; and the RGS Kennisbank,
  <https://www.referentiegrootboekschema.nl/definitieve-versie-rgs-39>
- Fetched: 2026-12-16
- Why it is kept: OpenCash only reports and never files (owner decision,
  2026-12-14), so the NT serves only as the definition of the report
  structure: the OB and VPB aangifte entry points and the KVK entry point
  `kvk-rpt-jaarverantwoording-2026-nlgaap-organisaties-zonder-winststreven`.
  The ODB documentation of 2026-12-14 names NT21_20261209 for the OB
  aangifte over 2027 and the VPB aangifte over 2026 (NT20 for OB tijdvakken
  in 2026, whose rubrieken the vendored ODB package already carries, so
  NT20 and the "SBR Light" variant are not cached). RGS 3.9 (final,
  2026-12-11) is the reference chart of accounts whose codes OpenCash's
  accounts carry. The workbook maps no account onto the NT: the RGS site
  calls the Excel version "een laagdrempelige versie van de RGS Taxonomie
  (zonder de koppelingen met SBR)"
  (<https://www.referentiegrootboekschema.nl/softwareontwikkelaars/aan-de-slag>),
  and the mapping onto NT entry points is in the RGS Taxonomie only. The
  RGS Taxonomie for NT21 has no entry point for
  `kvk-rpt-jaarverantwoording-2026-nlgaap-organisaties-zonder-winststreven`
  (<https://www.nltaxonomie.nl/rgs/nt21/rgs/20261209.b/entrypoints/>), so
  the mapping from accounts to that entry point is OpenCash's own work.
- Licence: none granted. Every NT file opens with "This file is part of the
  Dutch Taxonomy (Nederlandse Taxonomie; NT) / Intellectual Property of the
  State of the Netherlands"; neither sbr-nl.nl nor nltaxonomie.nl states
  reuse terms (sbr-nl.nl has no copyright page; the CC0 notice of
  <https://www.logius.nl/copyright> covers logius.nl only), and the NT also
  carries the RJ taxonomy of the Raad voor de Jaarverslaggeving. The RGS
  workbook and site state no terms either. So, by the rule of
  `.claude/rules/vendored-inputs.md`, cache only: code may be generated
  from the cached files and cite element names and RGS codes, but no copy is
  committed. One exception, decided by the owner on 2026-12-21 (#1396):
  OpenCash ships the RGS codes' short descriptions (Omschrijving (verkort))
  although no terms are stated, so a penningmeester can tell the codes
  apart. `scripts/rgs/generate-codes.py` writes them into
  `database/rgs/rgs-3.9.csv`; the workbook itself stays cache only.
  (Re-checked 2026-12-21: referentiegrootboekschema.nl still states no
  licence or reuse terms; RGS is under the governance of SBR since 2015.) Size alone (about 150 MB zipped, 1.1 GB unpacked per NT SBR
  package) would also rule out committing the packages whole.

## Files

- File NT21_20261217_SBR.zip: sha256 `ad039facd0a5de0a8ce9042d501662734d63de01953666b4844fcb88276c94d2` (SBR NT21 (SBR); 157266816 bytes)
  <https://www.sbr-nl.nl/sites/default/files/bestanden/taxonomie/NT21_20261217%20%28SBR%29.zip>
- File Definitieve_versie_RGS_3.9.xlsx: sha256 `c8984a1ed09bffcbcaa79deea1339ddeeca63330522935570fee458b25d99c49` (SBR RGS 3.9; 2653521 bytes)
  <https://www.referentiegrootboekschema.nl/sites/default/files/kennisbank/Definitieve%20versie%20RGS%203.9.xlsx>

## Refresh

1. Read the sbr-nl.nl releasekalender and the ODB documentation for the
   NT release each aangifte stream uses, and the RGS Kennisbank for a new
   RGS version.
2. Move or add the `SBR ...` row with the file URL and its sha256, and
   read the terms again.
3. Run `scripts/vendor/sbr-nt.sh` and `scripts/checks/versions.sh`.
