<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: EU trusted lists

Vendored verbatim by `scripts/vendor/trusted-lists.sh`. Never edit a file
here: change its `Trusted list ...` row in docs/VERSIONS.md and re-run the
script.

- Fetched: 2026-12-18
- Files: 1
- Tree digest: `a210d4f8ecb6e765f4b841b080e07ee65a19f3f1b70ee05c90c8d28908845231`
- Status: `nl-tsl.xml` is the Dutch trusted list (ETSI TS 119 612) of
  the Rijksinspectie Digitale Infrastructuur, the supervisory body under
  eIDAS art. 22, sequence number 81, issued 2026-12-16T15:00:00Z. Its XML
  signature is not checked; the sha256 a person pinned after reading the
  list is the trust.
- Licence: rdi.nl, "Voor deze website geldt de Creative Commons
  zero-verklaring (CC0 1.0)", read on 2026-12-18
  (<https://www.rdi.nl/copyright>).

## Files

- `nl-tsl.xml` sha256 `a9a2daab31ab2225e21cfc0e487570ac91e3aa392d08ee9bc8a785e432b18da5`
  <https://www.rdi.nl/site/binaries/content/assets/site-content/bestanden/current-tsl.xml>

## Refresh

1. A new list fails the run: diff it against the vendored one for the
   services the check anchors on (the CA/QC services for seals that issue
   the KvK seal, the QTST services of its time-stamp), then move the row's
   sha256.
2. Run \`scripts/vendor/trusted-lists.sh\` and \`scripts/checks/versions.sh\`.
