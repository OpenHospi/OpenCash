#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/payment-formats.sh
#
# Fetches the published sources the SEPA payment file (pain.001) writer is
# built against, cache only (.claude/rules/vendored-inputs.md): the ISO 20022
# pain.001.001.03 and pain.001.001.09 XSDs, the EPC SEPA Credit Transfer
# Customer-to-PSP implementation guidelines, the Betaalvereniging Nederland
# guidelines that add the Dutch usage rules to them, and each bank's own
# description of the pain.001 version it accepts. None of them grants a licence to
# redistribute without conditions, so the bytes land in the git-ignored
# .vendor-cache/payment-formats/ and only
# docs/specs/payment-formats/PROVENANCE.md is committed. The "Payment file
# format sources" row of docs/VERSIONS.md pins the sha256 of the cache tree.
#
# Usage:
#   scripts/vendor/payment-formats.sh          fetch into .vendor-cache/ and stamp
#   scripts/vendor/payment-formats.sh --check  fetch nothing; check the provenance
#                                              (and the cache, when present)
#
# Requires: curl, shasum, awk.
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"
# shellcheck source=scripts/vendor/lib/cache-only.sh
# shellcheck disable=SC1091
. "$root/scripts/vendor/lib/cache-only.sh"

name="payment-formats"
sha="$(corpus_pin_sha256 "$(corpus_pin_cell "Payment file format sources")")"

cache_entry iso20022/pain.001.001.09.xsd "https://www.iso20022.org/sites/default/files/documents/messages/pain/schemas/pain.001.001.09.xsd"
cache_entry epc/EPC132-08-SCT-C2PSP-IG-2025-v1.0.pdf "https://www.europeanpaymentscouncil.eu/sites/default/files/kb/file/2026-09/EPC132-08%20SCT%20C2PSP%20IG%202025%20V1.0.pdf"
cache_entry betaalvereniging/IG-C2B-SCT-2023-v1.0.pdf "https://www.betaalvereniging.nl/en/wp-content/uploads/sites/4/2025/11/Betaalvereniging-NL_IG-C2B-SEPA-Credit-Transfer_2023_v1.0.pdf"
cache_entry iso20022/pain.001.001.03.xsd "https://www.iso20022.org/sites/default/files/documents/messages/pain/schemas/pain.001.001.03.xsd"
cache_entry abn-amro/addendum-pain.001.001.09.pdf "https://assets.abnamro.com/api/public/content/addendum-abnamro-sepa-credit-transfer-initiation-pain-00100109.pdf"
cache_entry ing/onexml-rulebook-2023.pdf "https://assets.ing.com/m/10f425d15a96adc/original/File-format-description-OneXML-Rulebook-2023-for-Credit-Transfers-and-Direct-Debits.pdf"
cache_entry rabobank/generic-payment-file.pdf "https://media.rabobank.com/m/3d261c7f253f03ae/original/Format-description-Generic-Payment-File-pain-001.pdf"
cache_entry volksbank/regiobank-ig-sct.pdf "https://regiobank.nl/downloads/implementation-guidelines-betaalvereniging-nederland-credit.html"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    cache_check "$name" "$sha"
    corpus_check_done "payment file format sources, cache only"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/payment-formats.sh [--check]" ;;
esac

corpus_require curl shasum awk
fetched="$(corpus_fetched)"
cache_fetch "$name" "$sha"
# The same bytes keep the date they were first fetched on, so a re-run with
# nothing new leaves PROVENANCE.md as it is.
if grep -qF "\`$sha\`" "docs/specs/$name/PROVENANCE.md" 2>/dev/null; then
  fetched="$(corpus_provenance_value "docs/specs/$name/PROVENANCE.md" Fetched)"
fi
files="$(cache_file_list "$name")"

mkdir -p "docs/specs/$name"
cat > "docs/specs/$name/PROVENANCE.md" << PROV
<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream terms. -->

# Provenance: payment file format sources

Fetched verbatim by \`scripts/vendor/payment-formats.sh\` into the git-ignored
\`.vendor-cache/$name/\`. Never commit a copy and never edit it.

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
- Fetched: $fetched
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`.vendor-cache/$name/\`): \`$sha\`
- Licence: the ISO 20022 schemas fall under the ISO 20022 terms of use; the
  EPC allows reproduction for non-commercial purposes only, with the source
  acknowledged; the Betaalvereniging guide carries a disclaimer only; every
  bank document carries its bank's copyright or no terms at all. No copy is
  committed (mode \`cache\`).
- Not here: Triodos, bunq, Knab and Qonto publish no description of a
  pain.001 file to upload, so OpenCash offers no file for their accounts.
- Fixtures are synthetic; \`scripts/checks/iso20022-fixtures.sh\` validates
  every pain.001 fixture against the XSD of its version.

## Files

$files

## Refresh

1. Re-run the script; when it refuses, it prints the hash of every file.
   Read what changed in the file whose hash moved.
2. Move the "Payment file format sources" row of docs/VERSIONS.md to the
   new digest, re-run, and run \`scripts/checks/versions.sh\`.
PROV
say "$name: $(corpus_file_count ".vendor-cache/$name") files, digest $sha"
