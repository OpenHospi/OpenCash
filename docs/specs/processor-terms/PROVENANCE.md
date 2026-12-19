<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: the terms of OpenCash's processors (cache only)

- Sources: Hetzner Online GmbH's data processing agreement (`DPA_en.pdf`),
  its technical and organisational measures and its list of
  subcontractors, with the data-protection and cloud FAQ pages of
  docs.hetzner.com; Sentry's Data Processing Addendum 5.1.0 (May 29,
  2024), its Subprocessors 2.3.0 (June 1, 2026) and the data storage
  location page; Google Cloud's Data Processing Addendum, which covers
  Google Workspace, the two Workspace admin help pages
  `docs/ARCHITECTURE.md` 4.13 cites (data regions, SMTP relay) and the
  page that names the Google entity a customer contracts with
- What it is read for: the sub-processors of the verwerkersovereenkomst
  (`docs/legal/verwerkersovereenkomst.md`, `docs/ARCHITECTURE.md` 4.13)
  and the hosting design (`docs/research/hosting.md`)
- Licence: the Hetzner and Sentry pages state "All Rights Reserved" or
  nothing, and Google's addendum and entity page state nothing, so they
  are cache only.
  The two Workspace help pages are CC BY 4.0 by their footer; they are
  kept in this cache with the terms they are read with.
- Fetched: 2026-12-18 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/processor-terms/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `1a4253d129bc68d1b9016ee814b8716a468b32ac3defc19f694461b003c20d71`
  (the "Processor terms" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `hetzner/DPA_en.pdf` pin `c296623216f708fbd59a3adbcb2064618d9acc6953fa52750ae09a65f1999b13` (934940 bytes as served)
  <https://www.hetzner.com/AV/DPA_en.pdf>
- `hetzner/TOM_en.pdf` pin `909c29526f544131bf6c3bb4a9dbba084ab091adfb4783c420fba5b483e50d0b` (253044 bytes as served)
  <https://www.hetzner.com/AV/TOM_en.pdf>
- `hetzner/subcontractors.pdf` pin `c9b57ad50cd2bbb1d9023247b3462c0a43aed0c2d02d50090aa1b38f18a2f81c` (114184 bytes as served)
  <https://www.hetzner.com/AV/subcontractors.pdf>
- `hetzner/data-protection-at-hetzner.html` pin `b1bf68d5a3bbca0099a8f603ca6adf3ec10be7a5c1f1bde3f7166aee3a5aaa67` of its first `<article>` (432326 bytes as served)
  <https://docs.hetzner.com/general/company-and-policy/data-protection-at-hetzner/>
- `hetzner/cloud-servers-faq.html` pin `2d549dd3d60434a45aeb495475b1a2182018e3aa8d5accd403899372296c10be` of its first `<article>` (437472 bytes as served)
  <https://docs.hetzner.com/cloud/servers/faq/>
- `sentry/dpa.html` pin `1e7f952a1086fef02d2b51921559cefea551a361c56c304a98f0b0f4b82dfc0b` of its first `<main>` (239164 bytes as served)
  <https://sentry.io/legal/dpa/>
- `sentry/subprocessors.html` pin `de527fa511ead0fc5b1dabb1bcace34b14a39fcafa7514ed0bb6e19e36625303` of its first `<main>` (182704 bytes as served)
  <https://sentry.io/legal/subprocessors/>
- `sentry/data-storage-location.html` pin `24dc8323f63827c36c7f35e26fdffee920399231b4f39d405d12d50f5ea28ced` of its first `<main>` (230069 bytes as served)
  <https://docs.sentry.io/organization/data-storage-location/>
- `google/data-processing-addendum.html` pin `6ee5be970ba9879b71b28dcfeed927651b40fc1992f9dd97ceabcae5d8f734a5` of its first `<article>` (904425 bytes as served)
  <https://cloud.google.com/terms/data-processing-addendum/>
- `google/choose-a-geographic-location-for-your-data.html` pin `93f5e077cdeee06c3692bda46dd4fce250c802e531d202d02845ee9316ae9563` of its first `<article>` (128893 bytes as served)
  <https://knowledge.workspace.google.com/admin/compliance/choose-a-geographic-location-for-your-data>
- `google/route-outgoing-smtp-relay-messages-through-google.html` pin `580c1db6e3f92a1f3ef48044a15597e8a257d40aed3089d1dead0edddc3dc9d9` of its first `<article>` (334487 bytes as served)
  <https://knowledge.workspace.google.com/admin/gmail/advanced/route-outgoing-smtp-relay-messages-through-google>
- `google/google-entity.html` pin `59d2142de670a109d52ccb043c061894133d8e562a4271dff2eb54c61fc3419e` (617173 bytes as served)
  <https://cloud.google.com/terms/google-entity>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Processor terms" row.
2. Run `scripts/checks/versions.sh`.
