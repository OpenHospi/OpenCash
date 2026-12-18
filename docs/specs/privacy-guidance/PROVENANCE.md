<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: DPIA and processor guidance (cache only)

- Sources: the Autoriteit Persoonsgegevens' list of processing that always
  needs a DPIA, "Besluit inzake lijst van verwerkingen van persoonsgegevens
  waarvoor een gegevensbeschermingseffectbeoordeling (DPIA) verplicht is",
  Stcrt. 2019, 64418 (XML and PDF); Article 29 Working Party, "Guidelines on
  Data Protection Impact Assessment (DPIA)", WP248 rev.01 (4 October 2017),
  endorsed by the EDPB; EDPB Guidelines 07/2020 on the concepts of
  controller and processor in the GDPR, version 2.1 (7 July 2021)
- What it is read for: `docs/ARCHITECTURE.md` 4.11 (para. 149 of 07/2020 on
  a request to delete early) and 4.13 (the model DPIA, the WP248 criteria)
- Licence: WP248 and 07/2020 state none, so they are cache only. The AP
  list is a besluit published in the Staatscourant, free of copyright under
  Auteurswet art. 11; it is kept in this cache with the guidance it is read
  with.
- Fetched: 2026-12-18 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/privacy-guidance/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `ee72e1a1303c2641c13ef7d9cfafe1ea928a252bc415b9bb63d1fd549e0364b4`
  (the "Privacy guidance documents" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `ap/stcrt-2019-64418.xml` pin `fad0fa73d3ecf05624e835aa873838b53a6435f0bac63f3f4083999271eea482` (17174 bytes as served)
  <https://zoek.officielebekendmakingen.nl/stcrt-2019-64418.xml>
- `ap/stcrt-2019-64418.pdf` pin `7003538e9c53589ca1a1443edc2de98e4d31c70effa5212a6dfbcdc515928c4b` (264402 bytes as served)
  <https://zoek.officielebekendmakingen.nl/stcrt-2019-64418.pdf>
- `article29/wp248rev.01.pdf` pin `4de1ee2df6bbe9517847b45ba8b0657e7de4c1bd796f107d940df255ca6ded67` (1137918 bytes as served)
  <https://ec.europa.eu/newsroom/article29/redirection/document/47711>
- `edpb/EDPB_guidelines_202007_controllerprocessor_final_en.pdf` pin `f47d0428ebfab4e4767495bd87e11cbd370439105f35baf710fe9fb31a043e22` (859797 bytes as served)
  <https://www.edpb.europa.eu/system/files/2023-10/EDPB_guidelines_202007_controllerprocessor_final_en.pdf>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Privacy guidance documents" row.
2. Run `scripts/checks/versions.sh`.
