<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: FIDO Client to Authenticator Protocol v2.2 (cache only)

- Source: FIDO Alliance, "Client to Authenticator Protocol (CTAP)",
  Proposed Standard of 14 July 2025, the edition RFC 9864 and the W3C
  WebAuthn Level 3 Recommendation (`docs/specs/web-standards/`) cite
- What it is read for: the authenticator side of a passkey sign-in
  (`docs/ARCHITECTURE.md` 4.4); WebAuthn decides what OpenCash checks
- Licence: "Copyright © 2025 FIDO Alliance. All Rights Reserved." No
  reuse is granted, so it is cache only.
- Fetched: 2026-12-18 by `scripts/vendor/cached-pages.sh` into the
  git-ignored `.vendor-cache/fido-ctap/`. **No copy may be committed**:
  `scripts/checks/versions.sh` fails when one reaches this directory.
- Mode: cache
- Cache tree digest: `573f50459149c4b3b77966c655ea6a28911aadeb88e82528b9b25ab01fc2f1e2`
  (the "FIDO CTAP 2.2 document" row; sha256 over the sorted `pin  path` listing)

## Files

The pin of an HTML page is the sha256 of its text (scripts, styles,
comments and tags removed, a <time> reduced to its datetime, whitespace
collapsed), because the page carries a fresh nonce on every fetch and may
date itself relative to the day of the fetch. A page listed with an element
is pinned on the text of its first such element only, so a change to the
site's navigation or footer keeps the pin. The pin of a PDF or XML file is
the sha256 of its bytes.

- `fido-client-to-authenticator-protocol-v2.2-ps-20250714.html` pin `a2b6fa12ca870097aad2e396200ec507825fed67b7e3ed6ea70537ab9a14bb79` (1332982 bytes as served)
  <https://fidoalliance.org/specs/fido-v2.2-ps-20250714/fido-client-to-authenticator-protocol-v2.2-ps-20250714.html>

## Refresh

1. Run `scripts/vendor/cached-pages.sh`; a changed file fails with its
   name. Read the change against the citations, then move its pin in the
   script and the digest of the "FIDO CTAP 2.2 document" row.
2. Run `scripts/checks/versions.sh`.
