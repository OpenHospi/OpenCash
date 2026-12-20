<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: retention and file format guidance (cache only)

- Sources: Belastingdienst, "Uw geautomatiseerde administratie en de
  fiscale bewaarplicht", `AL 040 - 1Z*14FD` (July 2026), linked from
  <https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/themaoverstijgend/brochures_en_publicaties/uw_geautomatiseerde_administratie_en_de_fiscale_bewaarplicht>;
  it supersedes al0401z13fd, whose URL answers 404. The Ondernemersplein
  page "Facturen maken en versturen", published by the Rijksdienst voor
  Ondernemend Nederland (RVO). Nationaal Archief, "National Archives of the
  Netherlands preferred and acceptable formats", version 1.0 (November
  2016), the English translation of the Dutch list
- What it is read for: whether a re-encoded receipt photo may stand in for
  the paper (section 2.2.2 of the brochure) and its format
  (`docs/research/document-storage.md`)
- Licence: the Belastingdienst puts its text under CC0 but excepts images,
  and the PDF embeds them; the Ondernemersplein disclaimer forbids copying
  without KVK's written consent; the Nationaal Archief's terms allow reuse
  "tenzij anders vermeld" under no named licence, and the PDF embeds its
  logo. All three are cache only.
- Fetched: 2026-12-20 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/retention-guidance/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `b0eaa72da5fe4749538b6f5d9f4e92e12f39b32be55e27bbe65b21af18dad8b9`
  (the "Retention guidance documents" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `belastingdienst/geautomatiseerde_administratie_en_fiscale_bewaarplicht_al0401z14fd.pdf` pin `7e1e494d3c835bb336c0ff3a9d5246f2e4437a13d9a88890d1ab24f54edc98ff` (191726 bytes as served)
  <https://download.belastingdienst.nl/belastingdienst/docs/geautomatiseerde_administratie_en_fiscale_bewaarplicht_al0401z14fd.pdf>
- `ondernemersplein/facturen-maken-en-versturen.html` pin `ee1c856adb465a85c810c71ad5134b0f04db6ee75ee51150dfffa4d0b659a43c` of its first `<main>` (1505190 bytes as served)
  <https://ondernemersplein.overheid.nl/wetten-en-regels/facturen-maken-en-versturen/>
- `nationaal-archief/preferred-and-acceptable-formats.pdf` pin `889846e6486658aed786b541050dafc146a818b69b39e5c7515560a49b28d165` (579594 bytes as served)
  <https://www.nationaalarchief.nl/sites/default/files/field-file/National%20Archives%20of%20the%20Netherlands%20preferred%20and%20acceptable%20formats.pdf>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Retention guidance documents" row.
2. Run `scripts/checks/versions.sh`.
