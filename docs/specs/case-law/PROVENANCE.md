<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: case law the design cites (cache only)

- Sources: Rechtbank Overijssel 1 February 2017, ECLI:NL:RBOVE:2017:417,
  the open-data XML of data.rechtspraak.nl (an online service as a
  provider of a communication service, Sv 138g; `docs/ARCHITECTURE.md`
  4.14); Court of Justice of the EU 22 November 2022, joined cases C-37/20
  and C-601/20 (CELEX 62020CJ0037), the Dutch XHTML in Cellar (public
  access to the UBO register; `docs/ARCHITECTURE.md` 4.9)
- Licence: a Dutch judgment is free of copyright (Auteurswet art. 11,
  "rechterlijke uitspraken"); the Court's judgment states no terms in the
  file. Both are kept in this cache with the other cited documents.
- Fetched: 2026-12-18 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/case-law/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `2cd160f74e1e76bfeab7920ccb20da9d318ca8b47b407f0a028d9aad9605b072`
  (the "Case law documents" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `rechtspraak/ECLI_NL_RBOVE_2017_417.xml` pin `c267f6dfc00ad365587ff86ec874cdef1b4ef904405f03eea5e0a64373966bca` (24961 bytes as served)
  <https://data.rechtspraak.nl/uitspraken/content?id=ECLI:NL:RBOVE:2017:417>
- `curia/62020CJ0037.nl.xhtml` pin `d34a7e593912f2d513101967c1fd1374705329a9314f568b99c2f0dd3b468f34` (161231 bytes as served)
  <https://publications.europa.eu/resource/cellar/a0a0b6de-6a48-11ed-b14f-01aa75ed71a1.0020.05/DOC_1>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Case law documents" row.
2. Run `scripts/checks/versions.sh`.
