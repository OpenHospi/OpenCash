<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: Ponto Connect documentation (cache only)

- Sources: the Isabel API Hub documentation at
  <https://documentation.isabel.eu/>, Ponto Connect v2: the services page
  (`/ponto-connect/2/products`: access authorization, token basics,
  synchronizations, billing), getting started, go live, the FAQ, the
  changelog with the v2 migration notes, the API reference
  (`/ponto-connect/2/api/curl`), the webhook fundamentals and webhook API
  reference (`/webhooks`) and the security page (`/security`: mutual TLS,
  HTTP signatures, idempotency); and from <https://documentation.myponto.com/>
  Ponto's terms and conditions v5.0 (`/en/terms-and-conditions/v5.0`) and
  the Ponto Connect integrations page (`/developers/connect-integrations`)
- What it is read for: the Ponto Connect bank link (#181,
  `docs/ARCHITECTURE.md` 5)
- Form: both sites are single-page applications whose text ships in
  JavaScript chunks with a content hash in their name; the cache holds
  those chunks as served (the API Hub's main bundle carries most of the API
  reference), each pinned on its bytes. A redeploy renames the chunks, so a
  refresh first finds the new names from the site's `index.html`.
- Licence: the API Hub states only "Copyright | Isabel nv/sa", and Ponto's
  terms keep every intellectual property right with Isabel; no reuse is
  granted, so it is cache only.
- Fetched: 2026-12-19 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/ponto-connect/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `d0dc7ddf2f782d923e25e1acaec61f59b5652f97d6b6ed4e1749812aea6098df`
  (the "Ponto Connect documentation" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `isabel/index-D8sfIHga.js` pin `9aacec4a76c64d0b367c4601c18fe55d9921930a78b5165faede1c78260c864b` (5527411 bytes as served)
  <https://documentation.isabel.eu/assets/index-D8sfIHga.js>
- `isabel/Products-BH4OcaSQ.js` pin `ab91c852024111433bd5a376521c2151a88b0719aab588e8b9c37c6440429501` (79731 bytes as served)
  <https://documentation.isabel.eu/assets/Products-BH4OcaSQ.js>
- `isabel/GettingStarted-C4H5761C.js` pin `bc14d276002856865c6dc5df172cbcddd0cc77bde5a3f1ed04dbc3324c0c5a61` (3059 bytes as served)
  <https://documentation.isabel.eu/assets/GettingStarted-C4H5761C.js>
- `isabel/GoLive-D-bDRdKt.js` pin `ac11ca51f106fcdde40f73a5a072391eba64660ebdf035d4af7b2d6a805486c1` (2512 bytes as served)
  <https://documentation.isabel.eu/assets/GoLive-D-bDRdKt.js>
- `isabel/FAQ-C6mX19Ue.js` pin `fc7a5c39cc66177c380dc1095d22f8e18cd94ab805ea2fdec13491d79955c590` (8526 bytes as served)
  <https://documentation.isabel.eu/assets/FAQ-C6mX19Ue.js>
- `isabel/Changelog-DrxlQqPs.js` pin `4d8d27988bf96ae75b734cc1b3615129eeed386fd56bfd4d300778dd96653975` (17218 bytes as served)
  <https://documentation.isabel.eu/assets/Changelog-DrxlQqPs.js>
- `isabel/Api-UPMVYewd.js` pin `4a2884c5f23f7e36abdeaebf278495ae4a2411b0e08a1ecadc6d6ed233f9a993` (10527 bytes as served)
  <https://documentation.isabel.eu/assets/Api-UPMVYewd.js>
- `isabel/TheSynchronizationSection-DsetecCy.js` pin `307a44381a3c363f2f45c176674eb3d914f25ab7ac5e75d4c14ee2e0c1caf093` (65730 bytes as served)
  <https://documentation.isabel.eu/assets/TheSynchronizationSection-DsetecCy.js>
- `isabel/Webhooks-BMM68kLm.js` pin `3141e98e67bc7e3247ca49f5e6d31d8c9ea1da30784fc29c482ea60c98257257` (12538 bytes as served)
  <https://documentation.isabel.eu/assets/Webhooks-BMM68kLm.js>
- `isabel/Api-BObjXPDH.js` pin `41f7517c6b305da1d69ca6532612035a8b7582a8c7481aa01c4a80f74b3ee2f5` (2495 bytes as served)
  <https://documentation.isabel.eu/assets/Api-BObjXPDH.js>
- `isabel/Security-D_kZko2I.js` pin `ad9d5d81291f1d660995a505a8362daa7caba093904d8040aa54babd2814a9d9` (15656 bytes as served)
  <https://documentation.isabel.eu/assets/Security-D_kZko2I.js>
- `myponto/v5.0-VoYkJZie.js` pin `2f89a9e44a147a234d9d2338c924c8691be62d22e418390ebb76f6d9711afa2b` (166760 bytes as served)
  <https://documentation.myponto.com/assets/v5.0-VoYkJZie.js>
- `myponto/ConnectIntegrations-DDNiipaZ.js` pin `16173df08a720592ebae9bc743bf7f1f871892b0d83d69efd29e565a2d7145c8` (2416 bytes as served)
  <https://documentation.myponto.com/assets/ConnectIntegrations-DDNiipaZ.js>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Ponto Connect documentation" row.
2. Run `scripts/checks/versions.sh`.
