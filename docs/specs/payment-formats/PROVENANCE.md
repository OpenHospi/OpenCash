<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream terms. -->

# Provenance: payment file format sources

Fetched verbatim by `scripts/vendor/payment-formats.sh` into the git-ignored
`.vendor-cache/payment-formats/`. Never commit a copy and never edit it.

- Source: the ISO 20022 message schemas (<https://www.iso20022.org/>), the
  European Payments Council's SEPA Credit Transfer implementation
  guidelines (<https://www.europeanpaymentscouncil.eu/>) and the Dutch
  guidelines of Betaalvereniging Nederland, which add the Dutch usage rules
- Editions, each as the document states it: pain.001.001.09
  (CustomerCreditTransferInitiationV09); EPC132-08 SCT Customer-to-PSP
  Implementation Guidelines 2025 Version 1.0; NL IG SEPA Credit Transfer
  Customer-to-Bank 2023 v1.0 (November 2022, effective from 17 March 2024),
  built on EPC132-08 2023 v1.0 and pain.001.001.09
- Pin: the cache tree digest below; no URL is versioned, so the script
  refuses a fetch whose bytes moved
- Fetched: 2026-12-18
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `.vendor-cache/payment-formats/`): `ba63b1c7e4130a7776c0ad9052989e84073b72024f09ca93dab3cfe18e61bcc6`
- Licence: the ISO 20022 schema falls under the ISO 20022 terms of use; the
  EPC allows reproduction for non-commercial purposes only, with the source
  acknowledged; the Betaalvereniging guide carries a disclaimer only. No
  copy is committed (mode `cache`).
- Fixtures are synthetic; `scripts/checks/iso20022-fixtures.sh` validates
  every pain.001 fixture against the XSD.

## Files

- `iso20022/pain.001.001.09.xsd` sha256 `de038b373e47b0077b1832ddd81f4b2f1eb25d35721f62da1e38b7f5a09fda24`, from <https://www.iso20022.org/sites/default/files/documents/messages/pain/schemas/pain.001.001.09.xsd>
- `epc/EPC132-08-SCT-C2PSP-IG-2025-v1.0.pdf` sha256 `a2fbb49b9ab0cfd62f48dcf17ab9c5567313c4f435ca27e3bd5bd97c46a99982`, from <https://www.europeanpaymentscouncil.eu/sites/default/files/kb/file/2026-09/EPC132-08%20SCT%20C2PSP%20IG%202025%20V1.0.pdf>
- `betaalvereniging/IG-C2B-SCT-2023-v1.0.pdf` sha256 `a8bccc92df4727e6f52a7f526d9b7642765e00cef5607c27fa93d0fe2930a676`, from <https://www.betaalvereniging.nl/en/wp-content/uploads/sites/4/2025/11/Betaalvereniging-NL_IG-C2B-SEPA-Credit-Transfer_2023_v1.0.pdf>

## Refresh

1. Re-run the script; when it refuses, it prints the hash of every file.
   Read what changed in the file whose hash moved.
2. Move the "Payment file format sources" row of docs/VERSIONS.md to the
   new digest, re-run, and run `scripts/checks/versions.sh`.
