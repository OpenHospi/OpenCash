<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: the sources of the KvK extract check (cache only)

- Sources: ETSI EN 319 142-1 V1.2.1 and V1.3.1 (PAdES), EN 319 102-1
  V1.4.1 (signature validation), EN 319 412-5 V2.4.1 (QC statements) and
  TS 119 612 V2.4.1 (trusted lists); the KvK pages on the extract and on
  digitally certified documents; the Logius page on PKIoverheid
- What it is read for: the PAdES verifier (`crates/opencash-pades`) and
  the KvK extract check (`docs/ARCHITECTURE.md` 4.3)
- Licence: ETSI reserves reproduction ("No part of this document may be
  reproduced in any form, by any means and in any media, without the prior
  written authorization of ETSI"), so the standards
  are cache only; the KvK and Logius pages are kept in this cache with the
  standards they are read with.
- Fetched: 2026-12-18 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/signature-sources/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `2f2400961aef8ac8f56ec899141a257e63e7c1be05d869ff8fb9d79e6e0e102a`
  (the "Signature sources" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `etsi/en_31914201v010201p.pdf` pin `93e01407673ae22bdd0fadfc3a85df76411f1cfb1a3b53db47326a9d9658efb3` (215803 bytes as served)
  <https://www.etsi.org/deliver/etsi_en/319100_319199/31914201/01.02.01_60/en_31914201v010201p.pdf>
- `etsi/en_31914201v010301p.pdf` pin `10c8ee4bd975013fa7d9a1434f56e48e7f2fe847472f0557704e633ff74d4b4c` (255009 bytes as served)
  <https://www.etsi.org/deliver/etsi_en/319100_319199/31914201/01.03.01_60/en_31914201v010301p.pdf>
- `etsi/en_31910201v010401p.pdf` pin `11168f0059997cb58915c83ec1347fc66fdbabcd827e5ca7c23ecaf3cf457b3d` (1695899 bytes as served)
  <https://www.etsi.org/deliver/etsi_en/319100_319199/31910201/01.04.01_60/en_31910201v010401p.pdf>
- `etsi/en_31941205v020401p.pdf` pin `5ce35043d969b42eae8515b265a05fa94874e4251bf99a8586cd70422c527678` (112439 bytes as served)
  <https://www.etsi.org/deliver/etsi_en/319400_319499/31941205/02.04.01_60/en_31941205v020401p.pdf>
- `etsi/ts_119612v020401p.pdf` pin `83285a1069e369d225cf16a0051a46b1f9d8961b6ad5d66bb7650351309a5196` (596996 bytes as served)
  <https://www.etsi.org/deliver/etsi_ts/119600_119699/119612/02.04.01_60/ts_119612v020401p.pdf>
- `kvk/uittreksel-handelsregister.html` pin `98b6490ed898ffea401c8afcc0658277fa236e17c347ba8d74e963803e7bd4b2` of its first `<main>` (222717 bytes as served)
  <https://www.kvk.nl/producten-bestellen/uittreksel-handelsregister-kamer-van-koophandel/>
- `kvk/digitaal-gewaarmerkte-documenten.html` pin `0e37b18ce49c625e6ae80aa1eae138316ca88806af543c13324e623e5b7a5cef` of its first `<main>` (207950 bytes as served)
  <https://www.kvk.nl/producten-bestellen/digitaal-gewaarmerkte-documenten/>
- `logius/pkioverheid.html` pin `65c1c4f0fc88465631996e21bdc012d70195f649e9de2ea70df51bdef70babae` of its first `<main>` (59959 bytes as served)
  <https://www.logius.nl/onze-dienstverlening/toegang/pkioverheid>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Signature sources" row.
2. Run `scripts/checks/versions.sh`.
