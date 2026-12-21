<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: help pages of the packages a vereniging switches from (cache only)

- Sources: e-Boekhouden.nl, "Auditfile" in its Boekhoudtermen, the page
  that describes its auditfile export (the menu path, the layout per week
  or per month, and the versions 2.0 and 3.2)
- What it is read for: the synthetic e-Boekhouden.nl auditfile that
  `tests/it/xaf_eboekhouden.rs` reads in, and the steps in the manual page
  on switching (#1376)
- Licence: "© 2002 - 2026 e-Boekhouden.nl"; the page grants no reuse, so it
  is cache only.
- Fetched: 2026-12-21 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/switching-packages/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `587beda4182142a646de67a7bb1969ba382aca3151628c6de17736109e97d472`
  (the "Switching packages help pages" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `e-boekhouden/auditfile.html` pin `b74452da3a442c77ea541286a299d7142fd60edf13fce36b10f6c4bd3a91b04a` (54634 bytes as served)
  <https://www.e-boekhouden.nl/boekhoudtermen/auditfile>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Switching packages help pages" row.
2. Run `scripts/checks/versions.sh`.
