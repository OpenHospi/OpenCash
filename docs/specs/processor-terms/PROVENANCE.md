<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: the terms of OpenCash's processors (cache only)

- Sources: Hetzner Online GmbH's data processing agreement (`DPA_en.pdf`),
  its technical and organisational measures and its list of
  subcontractors, with the data-protection and cloud FAQ pages of
  docs.hetzner.com; Sentry's Data Processing Addendum 5.1.0 (May 29,
  2024), its Subprocessors 2.3.0 (June 1, 2026) and the data storage
  location page; Google Cloud's Data Processing Addendum, which covers
  Google Workspace, and the two Workspace admin help pages
  `docs/ARCHITECTURE.md` 4.13 cites (data regions, SMTP relay)
- What it is read for: the sub-processors of the verwerkersovereenkomst
  (`docs/legal/verwerkersovereenkomst.md`, `docs/ARCHITECTURE.md` 4.13)
  and the hosting design (`docs/research/hosting.md`)
- Licence: the Hetzner and Sentry pages state "All Rights Reserved" or
  nothing, and Google's addendum states nothing, so they are cache only.
  The two Workspace help pages are CC BY 4.0 by their footer; they are
  kept in this cache with the terms they are read with.
- Fetched: 2026-12-18 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/processor-terms/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `3554beb0b43acd983405be40ce9e5a26de153a3f3544a042055a11fd8b1d2f25`
  (the "Processor terms" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch; the pin of a PDF or XML file
is the sha256 of its bytes.

- `hetzner/DPA_en.pdf` pin `c296623216f708fbd59a3adbcb2064618d9acc6953fa52750ae09a65f1999b13` (934940 bytes as served)
  <https://www.hetzner.com/AV/DPA_en.pdf>
- `hetzner/TOM_en.pdf` pin `909c29526f544131bf6c3bb4a9dbba084ab091adfb4783c420fba5b483e50d0b` (253044 bytes as served)
  <https://www.hetzner.com/AV/TOM_en.pdf>
- `hetzner/subcontractors.pdf` pin `c9b57ad50cd2bbb1d9023247b3462c0a43aed0c2d02d50090aa1b38f18a2f81c` (114184 bytes as served)
  <https://www.hetzner.com/AV/subcontractors.pdf>
- `hetzner/data-protection-at-hetzner.html` pin `0369ce664a52a36e301ffe6ceb214c53f3e68ce630de6cadfba1947c6eaaa297` (432326 bytes as served)
  <https://docs.hetzner.com/general/company-and-policy/data-protection-at-hetzner/>
- `hetzner/cloud-servers-faq.html` pin `69aa4026cf312d4734c8e3dabd77f720874df6125a5bd376dda057bf73b354c5` (437472 bytes as served)
  <https://docs.hetzner.com/cloud/servers/faq/>
- `sentry/dpa.html` pin `2b973c19bbc2ab74d6c9c162daab1b7c6b2eeba5ffe3232d68a516087fece912` (239164 bytes as served)
  <https://sentry.io/legal/dpa/>
- `sentry/subprocessors.html` pin `51887f0acfaf9c346a00df31571792c2db6ff60e42f2788c7ad192fbadef9bfe` (182704 bytes as served)
  <https://sentry.io/legal/subprocessors/>
- `sentry/data-storage-location.html` pin `a1748d91c57a6aca2dc67143ef2be1ee0588c0d10cf4196ada61785982e9deb5` (230069 bytes as served)
  <https://docs.sentry.io/organization/data-storage-location/>
- `google/data-processing-addendum.html` pin `d6cbcf351b1792d1d5c9a70c4c27a6738d1315fe3dac13cef24be4f0a8c5d0c7` (904425 bytes as served)
  <https://cloud.google.com/terms/data-processing-addendum/>
- `google/choose-a-geographic-location-for-your-data.html` pin `d83b97fb83dfbf5b229a5a7528ac5e3def38ff37c3003c51f4c16321a9c481ab` (128893 bytes as served)
  <https://knowledge.workspace.google.com/admin/compliance/choose-a-geographic-location-for-your-data>
- `google/route-outgoing-smtp-relay-messages-through-google.html` pin `47fb84cde6bfc88a867fa4117610fd61bfb151ad402bd38cc1b594590b3ea125` (334487 bytes as served)
  <https://knowledge.workspace.google.com/admin/gmail/advanced/route-outgoing-smtp-relay-messages-through-google>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "Processor terms" row.
2. Run `scripts/checks/versions.sh`.
