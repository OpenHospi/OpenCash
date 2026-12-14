<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: OWASP Application Security Verification Standard 5.0.0

Vendored verbatim by `scripts/vendor/owasp-asvs.sh`. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/OWASP/ASVS>, published at
  <https://owasp.org/www-project-application-security-verification-standard/>
- Pin: commit `5cf9b032440be53ce345ab3c130fda46ba1ce7a2` (tag `v5.0.0_release`, 2025-05-30T09:34:29Z)
- Fetched: 2026-12-14
- Licence: Creative Commons Attribution-ShareAlike 4.0 International, the
  repository's `LICENSE.md` file, vendored beside this file
  ("Attribution-ShareAlike 4.0 International"), which
  `5.0/en/0x01-Frontispiece.md` states for the standard itself: "This
  document is released under the Creative Commons Attribution-ShareAlike
  4.0 International License." This copy is
  unmodified; the attribution is this file: the material is the OWASP
  Foundation's ASVS project's, from the source above.
- Layout: the upstream paths, unchanged
- Files: 29
- Tree digest (sha256 over the sorted per-file `sha256  path` listing,
  `PROVENANCE.md` excluded): `61441a5ebb6053a8ee1610488f21587989bbbfff385521930be2e05a7a13ec72`

## What is here

`5.0/en/` holds the Markdown sources of the English 5.0.0 edition, one file
per chapter: `0x10-V1-Encoding-and-Sanitization.md` to
`0x26-V17-WebRTC.md` carry the requirements, each a table row whose first
cell is the bold id `<chapter>.<section>.<requirement>` under a
`## V<chapter>.<section>` heading. The rendered PDF, the Word file and the
CSV, JSON and XML exports are not vendored.

## Refresh

1. Move the "OWASP ASVS source" row of docs/VERSIONS.md to the new release
   tag and its commit.
2. Run `scripts/vendor/owasp-asvs.sh`, read the diff against the
   citations that use it, and run `scripts/checks/versions.sh` and
   `scripts/checks/asvs-citations.sh`.
