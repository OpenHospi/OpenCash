<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: W3C Recommendations and IANA registries

Vendored verbatim by `scripts/vendor/web-standards.sh`. Never edit a file
here: change its `Web standard ...` row in docs/VERSIONS.md and re-run the
script.

- Fetched: 2026-12-16
- Files: 5
- Tree digest: `0eba2ef63389d7f6e82e29c44fc49e157299673ed4834d0cea195195c876a09d`
- Status: Web Authentication Level 3 is a W3C Recommendation of
  2026-08-25; XML 1.0 (Fifth Edition) a W3C Recommendation of 2008-11-26;
  the COSE registry is the IANA protocol registry as served on the fetch
  date.
- Licence, W3C: Web Authentication Level 3 links the W3C Software and
  Document License, vendored as `w3c-software-and-document-license.html`:
  "Permission to copy, modify, and distribute this work, with or without
  modification, for any purpose and without fee or royalty is hereby
  granted, provided that you include the following on ALL copies of the
  work or portions thereof, including modifications", first among them
  "The full text of this NOTICE in a location viewable to users of the
  redistributed or derivative work." XML 1.0 links the W3C document
  license, which now redirects to the W3C Document License (2023), vendored
  as `w3c-document-license.html`: "Permission to copy, and distribute the
  contents of this document ... in any medium for any purpose and without
  fee or royalty is hereby granted", with a link to the original, its
  copyright notice and its status. Both documents are unmodified and carry
  their own copyright notice; this file gives the link and the status.
- Licence, IANA: <https://www.iana.org/help/licensing-terms>, read on
  2026-12-16: the Protocol Registries "may be freely used by any party for
  any purpose", and IANA and the IETF "affirm that any applicable rights
  that they may have in the Protocol Registries are subject to the Creative
  Commons CC0 1.0 dedication."

## Files

- `webauthn-3.html` sha256 `157030c980d44a3ce4b1ec5bcfaa16790c7dfefac20709af6ed2b11c7120970b`
  <https://www.w3.org/TR/2026/REC-webauthn-3-20260825/>
- `xml-1.0-fifth-edition.html` sha256 `f58a4b9e1e5b8bac13fb55c4e5c7c8c5e2c176aa45ee68e2f1ab2498511927ec`
  <https://www.w3.org/TR/2008/REC-xml-20081126/>
- `iana-cose.xml` sha256 `bebb64ce5d0927b8d1da60ca8ad7518b4b48e3a74936becafb6b9334cc50bb2a`
  <https://www.iana.org/assignments/cose/cose.xml>
- `w3c-software-and-document-license.html` sha256 `249178c0c4809e8b79368694dcb50d1cd768e13baac054bf74621af345b7cb42`
  <https://www.w3.org/copyright/software-license-2023/>
- `w3c-document-license.html` sha256 `4737e4d64d660e9cb653c0e8620f6ce3874a873f209f440323b1d1e9ccb14071`
  <https://www.w3.org/copyright/document-license-2023/>

## Refresh

1. A newer W3C edition gets a new dated URL: move the row to it and read
   the change against the citations (`resources/js/passkey.ts`,
   `src/http/handlers/sign_in.rs` for WebAuthn).
2. An IANA registry or licence page that changed fails the run: read the
   change, then move the row's sha256.
3. Run `scripts/vendor/web-standards.sh` and `scripts/checks/versions.sh`.
