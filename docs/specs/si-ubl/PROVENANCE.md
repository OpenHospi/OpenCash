<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: SI-UBL 2.0 (NLCIUS) validation artefacts

Vendored verbatim by `scripts/vendor/si-ubl.sh`. Never edit a file here:
change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/peppolautoriteit-nl/validation>, the validation artefacts the Peppol
  Autoriteit NL (formerly Stichting Simplerinvoicing) publishes for SI-UBL 2.0,
  the Dutch Core Invoice Usage Specification (NLCIUS) of EN 16931 in UBL 2.1
- Pin: tag `2026-11-27`, commit `3e61a0b7ff89142e0844a5a1e6bb312b8c0dab15` (committed 2026-11-27T14:02:40Z); the
  Changelog names SI-UBL 2.0 (NLCIUS) 2.0.3.14
- Fetched: 2026-12-20
- Licence: the repository is MIT (`LICENSE.txt`, Copyright (c) 2017
  Stichting Simplerinvoicing); the CEN/TC 434 Schematron under
  `schematron/si-ubl-2.0/CenPC434/` is Apache License 2.0 (its own
  `LICENSE.txt`). Both are vendored beside the files, which are unmodified.
- EN 16931 itself: EN 16931-1:2017 is a CEN standard sold by the national
  standards bodies (NEN in the Netherlands) and is not vendored. OpenCash
  cites its business rules (BR-*, BR-CO-*, BR-S-*) through the CEN/TC 434
  Schematron here, whose `abstract/EN16931-model.sch` states each rule
  with its EN 16931 identifier and text, and through Peppol BIS Billing 3.0
  (`docs/specs/peppol-bis-billing/PROVENANCE.md`, cache only).
- Layout: the upstream paths, unchanged
- Files: 13
- Tree digest (sha256 over the sorted per-file `sha256  path` listing,
  `PROVENANCE.md` excluded): `7a1f65d7016f3cc0c65e36563edf595432c284c22ff672c4eeb30c8842d8c1b0`

## What is here

- `Changelog`
- `LICENSE.txt`
- `README.md`
- `schematron/si-ubl-2.0.sch`
- `schematron/si-ubl-2.0/si-ubl-2.0-nlcius.sch`
- `schematron/si-ubl-2.0/CenPC434/EN16931-UBL-validation.sch`
- `schematron/si-ubl-2.0/CenPC434/LICENSE.txt`
- `schematron/si-ubl-2.0/CenPC434/README`
- `schematron/si-ubl-2.0/CenPC434/UBL/EN16931-UBL-model.sch`
- `schematron/si-ubl-2.0/CenPC434/UBL/EN16931-UBL-syntax.sch`
- `schematron/si-ubl-2.0/CenPC434/abstract/EN16931-model.sch`
- `schematron/si-ubl-2.0/CenPC434/abstract/EN16931-syntax.sch`
- `schematron/si-ubl-2.0/CenPC434/codelist/EN16931-UBL-codes.sch`

## Refresh

1. When the Peppol Autoriteit NL publishes a new release
   (`gh api repos/peppolautoriteit-nl/validation/releases`), move the "SI-UBL 2.0 validation" row of
   docs/VERSIONS.md to its tag and commit (`gh api
   repos/peppolautoriteit-nl/validation/git/ref/tags/<tag>`, dereferenced).
2. Run `scripts/vendor/si-ubl.sh`, read the diff of the rules against the
   reader in `crates/opencash-ubl`, and run `scripts/checks/versions.sh`.
