<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: Peppol network sources (cache only)

- Sources: from the OpenPeppol Confluence, the Peppol Authority Specific
  Requirements of the Netherlands (the "Peppol Authority Specific
  Requirements" page), the Peppol Service Provider Agreement v4.0.2
  (approved 28 May 2025, the "Peppol Agreements" page) and Internal
  Regulations Part II, Use of the Peppol Network, v5.0.0 (approved
  7 October 2026, the "Internal Regulations" page); from peppol.nl the pages
  "Aansluiten op Peppol als softwareleverancier", "Aansluiten op Peppol via
  een serviceprovider" (the NPa list of service providers) and the news item
  "Kabinet kiest voor verplichte e-facturatie tussen bedrijven vanaf 2030";
  from peppolautoriteit.nl "Aanmelden als serviceprovider"
- What it is read for: receiving e-invoices over Peppol through the
  vereniging's own service provider (#1155, `docs/ARCHITECTURE.md` 5.3,
  `docs/research/peppol-providers.md`)
- Licence: the OpenPeppol documents state no licence for reuse, and the
  peppol.nl and NPa pages were not read for one, so it is cache only.
- Fetched: 2026-12-20 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/peppol-network/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `71dc9a23b2f8d653c1aa64d3d55b4e02db1e5c66b0d78ee8f2b431e4bbfca470`
  (the "Peppol network sources" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `openpeppol/nl-pasr.pdf` pin `171be1ea7533754ae6f7827a4e961678317e84295d1b35f277a17c3210972d4b` (134055 bytes as served)
  <https://openpeppol.atlassian.net/wiki/rest/api/content/2889318401/child/attachment/att4056416259/download>
- `openpeppol/service-provider-agreement-4.0.2.pdf` pin `ebfa9e7269899d69426d77fbce3876f68ce92f9f92b6843f1d70509c4ea8af2e` (704056 bytes as served)
  <https://openpeppol.atlassian.net/wiki/rest/api/content/2889089036/child/attachment/att4362731521/download>
- `openpeppol/internal-regulations-part-ii-5.0.0.pdf` pin `e3d5c4784fab040b20e6fe6c8bdaedf45d713b0b6d8c292b318b6481a0f8a31b` (1087280 bytes as served)
  <https://openpeppol.atlassian.net/wiki/rest/api/content/3963191334/child/attachment/att5764382735/download>
- `peppol-nl/aansluiten-op-peppol-als-softwareleverancier.html` pin `e9785c937d3f196f6fe3e7fb7b274d9cbb9a33772ecb1c4138639841dd191429` of its first `<main>` (31725 bytes as served)
  <https://www.peppol.nl/nl/aansluiten-op-peppol-als-softwareleverancier>
- `peppol-nl/aansluiten-op-peppol-een-serviceprovider.html` pin `3b08787fbe149b0f97c96b389353d070b65e8133f57900d026aaf289c270a149` of its first `<main>` (30214 bytes as served)
  <https://www.peppol.nl/nl/aansluiten-op-peppol-een-serviceprovider>
- `peppol-nl/kabinet-kiest-voor-verplichte-e-facturatie-tussen-bedrijven-vanaf-2030.html` pin `a52b31e8717896fa82ddccfce9da4b41f1d0d8023cf91c8e7425b8e7195b26d4` of its first `<main>` (20663 bytes as served)
  <https://www.peppol.nl/nl/nieuws/kabinet-kiest-voor-verplichte-e-facturatie-tussen-bedrijven-vanaf-2030>
- `npa/aanmelden-als-serviceprovider.html` pin `8d3cb22be56960617fbf9d3d9333b69d5b508c26332aac954d45f8b4ecdb28bf` of its first `<main>` (260569 bytes as served)
  <https://www.peppolautoriteit.nl/aanmelden-als-serviceprovider>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Peppol network sources" row.
2. Run `scripts/checks/versions.sh`.
