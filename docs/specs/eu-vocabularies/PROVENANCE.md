<!-- This file describes third-party material; it keeps its upstream terms. -->

# Provenance: EU Vocabularies, Countries and territories

Fetched verbatim by `scripts/vendor/eu-countries.sh`. Never edit it; move the
pin and re-run the script.

- Source: https://publications.europa.eu/resource/cellar/07ed8d46-2b56-11e7-9412-01aa75ed71a1.0001.11/DOC_1 (the XML distribution of
  <http://publications.europa.eu/resource/authority/country>, Publications
  Office of the European Union)
- Version: 20261209-0
- Fetched: 2026-12-20
- sha256: `f688e26661099740bfd6132878da57f28327cc01a2177591deae8831d84dd642` (`countries.xml`)
- Licence: reuse under Commission Decision 2011/833/EU (vendored in
  `docs/specs/eur-lex/32011D0833.nl.xhtml`), the licence data.europa.eu
  names for every distribution of the table; art. 6 asks that the source is
  acknowledged.
- Use: a record with a `protocol.order` of `EU-01` to `EU-27` is a member
  state of the European Union; its `code-3166-1-alpha-2` and its
  `op-styleguide` code (EL for Greece) are the prefixes Richtlijn
  2006/112/EG art. 215 allows for a btw identification number.

## Refresh

1. The URL always serves the newest version, so the script refuses once the
   Publications Office publishes another. Read what changed in the member
   states, then move the "EU countries and territories table" row of docs/VERSIONS.md to the new version
   and sha256.
2. Run this script, `scripts/checks/versions.sh` and the test of the btw
   prefixes in `src/models/booking/tests.rs`.
