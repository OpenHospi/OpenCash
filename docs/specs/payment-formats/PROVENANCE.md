<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream terms. -->

# Provenance: payment file format sources

Fetched verbatim by `scripts/vendor/payment-formats.sh` into the git-ignored
`.vendor-cache/payment-formats/`. Never commit a copy and never edit it.

- Source: the ISO 20022 message schemas (<https://www.iso20022.org/>), the
  European Payments Council's SEPA Credit Transfer implementation
  guidelines (<https://www.europeanpaymentscouncil.eu/>), the Dutch
  guidelines of Betaalvereniging Nederland, which add the Dutch usage rules,
  and the descriptions ABN AMRO, ING, Rabobank and de Volksbank (as
  RegioBank) publish of the pain.001 file their business banking takes
- Editions, each as the document states it: pain.001.001.03
  (CustomerCreditTransferInitiationV03) and pain.001.001.09
  (CustomerCreditTransferInitiationV09); EPC132-08 SCT Customer-to-PSP
  Implementation Guidelines 2025 Version 1.0; NL IG SEPA Credit Transfer
  Customer-to-Bank 2023 v1.0 (November 2022, effective from 17 March 2024),
  built on EPC132-08 2023 v1.0 and pain.001.001.09, also as RegioBank
  publishes it; ABN AMRO addendum pain.001.001.09 (July 2023); ING OneXML
  usage guide, rulebook 2023, Version 5.3 (December 2026), for InsideBusiness
  Payments; Rabobank Generic Payment File, Version 1.9.3 (February 2021),
  pain.001.001.03, for Rabobank Internetbankieren (Professional) and Rabo
  Business Banking
- Pin: the cache tree digest below; no URL is versioned, so the script
  refuses a fetch whose bytes moved
- Fetched: 2026-12-18
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `.vendor-cache/payment-formats/`): `2fed6723a352b8cd5656c088b23dadf90ce38d785aa68aa0308a57b5b2fa0887`
- Licence: the ISO 20022 schemas fall under the ISO 20022 terms of use; the
  EPC allows reproduction for non-commercial purposes only, with the source
  acknowledged; the Betaalvereniging guide carries a disclaimer only; every
  bank document carries its bank's copyright or no terms at all. No copy is
  committed (mode `cache`).
- Not here: Triodos, bunq, Knab and Qonto publish no description of a
  pain.001 file to upload, so OpenCash offers no file for their accounts.
- Fixtures are synthetic; `scripts/checks/iso20022-fixtures.sh` validates
  every pain.001 fixture against the XSD of its version.

## Files

- `iso20022/pain.001.001.09.xsd` sha256 `de038b373e47b0077b1832ddd81f4b2f1eb25d35721f62da1e38b7f5a09fda24`, from <https://www.iso20022.org/sites/default/files/documents/messages/pain/schemas/pain.001.001.09.xsd>
- `epc/EPC132-08-SCT-C2PSP-IG-2025-v1.0.pdf` sha256 `a2fbb49b9ab0cfd62f48dcf17ab9c5567313c4f435ca27e3bd5bd97c46a99982`, from <https://www.europeanpaymentscouncil.eu/sites/default/files/kb/file/2026-09/EPC132-08%20SCT%20C2PSP%20IG%202025%20V1.0.pdf>
- `betaalvereniging/IG-C2B-SCT-2023-v1.0.pdf` sha256 `a8bccc92df4727e6f52a7f526d9b7642765e00cef5607c27fa93d0fe2930a676`, from <https://www.betaalvereniging.nl/en/wp-content/uploads/sites/4/2025/11/Betaalvereniging-NL_IG-C2B-SEPA-Credit-Transfer_2023_v1.0.pdf>
- `iso20022/pain.001.001.03.xsd` sha256 `6bb5c6f24250ab807f31f6164142bafd6d43bad8d162a926e258ff4c11e128af`, from <https://www.iso20022.org/sites/default/files/documents/messages/pain/schemas/pain.001.001.03.xsd>
- `abn-amro/addendum-pain.001.001.09.pdf` sha256 `960c58f11f7054364dfe9e64e797cf09ce3c7bb1e146c8e2802c1f1b2748341b`, from <https://assets.abnamro.com/api/public/content/addendum-abnamro-sepa-credit-transfer-initiation-pain-00100109.pdf>
- `ing/onexml-rulebook-2023.pdf` sha256 `0539bca72791e7b3d6082b5999c91b6085dfde078f0668741be9dd0dfb89c9a0`, from <https://assets.ing.com/m/10f425d15a96adc/original/File-format-description-OneXML-Rulebook-2023-for-Credit-Transfers-and-Direct-Debits.pdf>
- `rabobank/generic-payment-file.pdf` sha256 `24497a0658a3c3d6f16082a2ec61907e2e199ed0e5e0573cfa070e4f9c6241d8`, from <https://media.rabobank.com/m/3d261c7f253f03ae/original/Format-description-Generic-Payment-File-pain-001.pdf>
- `volksbank/regiobank-ig-sct.pdf` sha256 `fffc8343774c5ec2a006b9f07e540982c7f1bd0922489b1535b5fac9f3a5161d`, from <https://regiobank.nl/downloads/implementation-guidelines-betaalvereniging-nederland-credit.html>

## Refresh

1. Re-run the script; when it refuses, it prints the hash of every file.
   Read what changed in the file whose hash moved.
2. Move the "Payment file format sources" row of docs/VERSIONS.md to the
   new digest, re-run, and run `scripts/checks/versions.sh`.
