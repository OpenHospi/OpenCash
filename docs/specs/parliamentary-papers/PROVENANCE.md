<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: parliamentary papers the design cites (cache only)

- Sources: Kamerstukken II 2017/18, 34 851, nr. 3, the memorie van
  toelichting of the Uitvoeringswet Algemene verordening
  gegevensbescherming, as the XML of zoek.officielebekendmakingen.nl
  (UAVG art. 22 lid 2 onder c and AVG art. 9 lid 2 onder d; #603)
- Licence: the site states no reuse terms in the file, so it is kept in
  this cache with the other cited documents.
- Fetched: 2026-12-18 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/parliamentary-papers/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `1d54e2b240e631260764d1e8549c9ba915ec9f344b1a8f52a2dc7f06f8bf531c`
  (the "Parliamentary papers" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `kst-34851-3.xml` pin `65d138b45a6f4f3b4c364add4c341c81f10bb759fe5f8aa51c47c46c448e238e` (745748 bytes as served)
  <https://zoek.officielebekendmakingen.nl/kst-34851-3.xml>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Parliamentary papers" row.
2. Run `scripts/checks/versions.sh`.
