#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/bank-formats.sh
#
# Fetches the published sources the camt.053 bank statement reader is built
# against, cache only (.claude/rules/vendored-inputs.md): the ISO 20022
# camt.053.001.02 and .001.08 XSDs and the Bank Transaction Codes external
# code sets, the Betaalvereniging implementation
# guide, and the format descriptions and samples of the banks that offer a
# vereniging an account. None of them grants a licence to redistribute, so
# the bytes land in the git-ignored .vendor-cache/bank-formats/ and only
# docs/specs/bank-formats/PROVENANCE.md is committed. The "Bank statement
# format sources" row of docs/VERSIONS.md pins the sha256 of the cache tree;
# the file list is below. No URL is versioned, so the script refuses a fetch
# whose bytes moved and prints the hash of every file.
#
# Usage:
#   scripts/vendor/bank-formats.sh          fetch into .vendor-cache/ and stamp
#   scripts/vendor/bank-formats.sh --check  fetch nothing; check the provenance
#                                           (and the cache, when present)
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

name="bank-formats"
sha="$(corpus_pin_sha256 "$(corpus_pin_cell "Bank statement format sources")")"

iso="https://www.iso20022.org/sites/default/files/documents/messages/camt/schemas"
bvn="https://www.betaalvereniging.nl/wp-content/uploads/2025/11"
ing="https://assets.ing.com"
rabo="https://media.rabobank.com"

cache_entry iso20022/camt.053.001.02.xsd "$iso/camt.053.001.02.xsd"
cache_entry iso20022/camt.053.001.08.xsd "$iso/camt.053.001.08.xsd"
cache_entry iso20022/btc-external-code-sets.docx "https://www.iso20022.org/sites/default/files/media/file/BTC_ExternalCodeListDescription_Nov2025.docx"
cache_entry betaalvereniging/IG-camt053-v2.0.pdf "$bvn/IG-Bank-to-Customer-Statement-CAMT-053-v2.0.pdf"
cache_entry betaalvereniging/IG-camt053-v1.1.pdf "$bvn/IG-Bank-to-Customer-Statement-CAMT-053-v1-1.pdf"
cache_entry abn-amro/camt053-addendum.pdf "https://assets.abnamro.com/api/public/content/addendum-on-the-xmk-message-bank-to-customer-statement.pdf"
cache_entry abn-amro/camt053-sample.zip "https://www.abnamro.nl/nl/media/CAMT053-voorbeeldbestand_tcm16-75146.zip"
cache_entry volksbank/asn-camt053.pdf "https://www.asnbank.nl/downloads/formaatbeschrijving-camt053.html"
cache_entry volksbank/sns-camt053.pdf "https://www.snsbank.nl/particulier/support/download-tonen-op-pagina/sns-formaatbeschrijving-camt053.html"
cache_entry volksbank/regiobank-camt053.pdf "https://www.regiobank.nl/downloads/technische-specificaties-van-camt.053.html"
cache_entry triodos/camt053.pdf "https://www.triodos.nl/downloads/camt053-formaatbeschrijving?id=78266bc3bd46"
cache_entry ing/camt053-v2.pdf "$ing/m/4ec4044b9f46788a/original/ING_Format_Description_-CGI_version-_CAMT_053_001_02-March-25.pdf"
cache_entry ing/camt053-v8.pdf "$ing/m/42125763e495edce/original/Camt_v8_CGI_Specifications_camt_053_001_08-_BankToCustomerStatementV08_20250526_1409-xlsx.pdf"
cache_entry ing/mt940-mt942.pdf "$ing/m/3e1f3e9e469d92fc/original/ING-Format-Description-Structured-MT940-MT942-Version-4-Strategic-v6-0-dd-01Aug2023.pdf"
cache_entry ing/camt053-v2-samples.pdf "$ing/asset/1beec6bb-4d01-46ff-b919-16286b286c1c/Sample-FIles-CAMT-v2.pdf"
cache_entry ing/camt053-v8-sample.xml "$ing/m/7250f7bbf11854a4/original/CAMT-053-v8-Sample.xml"
cache_entry ing/mt940-samples.pdf "$ing/m/33b5fb41d9d72026/original/Sample-Files-MT940.pdf"
cache_entry ing/codification-annex.pdf "$ing/m/3235595966a614f9/original/Codification-Annex-ING-update-2026-03-02.pdf"
cache_entry rabobank/camt053.pdf "$rabo/asset/c52f6b6c-47b0-43bc-b929-a1f53e8e0819/Format-description-CAMT-053.pdf"
cache_entry rabobank/transaction-sort-codes.xlsx "$rabo/asset/3673705e-9384-4db9-915f-a05752570a20/Transaction-sort-codes_Feb24.xlsx"
cache_entry rabobank/samples.zip "$rabo/m/43178a713aab26b8/original/Sample-files-SWIFT-FileAct-2024.zip"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    cache_check "$name" "$sha"
    corpus_check_done "bank statement format sources, cache only"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/bank-formats.sh [--check]" ;;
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

# Provenance: bank statement format sources

Fetched verbatim by \`scripts/vendor/bank-formats.sh\` into the git-ignored
\`.vendor-cache/$name/\`. Never commit a copy and never edit it.

- Source: the ISO 20022 message schemas (<https://www.iso20022.org/>), the
  Betaalvereniging Nederland implementation guide for camt.053.001.02, and
  the format descriptions and samples ABN AMRO, de Volksbank (ASN Bank, SNS,
  RegioBank), Triodos, ING and Rabobank publish for business accounts
- Editions, each as the document states it, or its PDF dates where it
  states none: camt.053.001.02 (2009) and camt.053.001.08 (2019) XSDs; the Bank
  Transaction Codes external code sets, Version 8.0 (November 2025);
  BVN IG v2.0 (June 2016) and v1.1 (October 2013); ABN AMRO addendum v1.5
  (July 2015) and its sample file (2013-10-30); ASN Bank (no edition, PDF
  of 2022-05-16), SNS 8.4735.00 (30-07-2024), RegioBank (26-07-2024);
  Triodos (no edition, PDF of 2014-04-10, modified 2019-11-22); ING
  CAMT.053 v2 (March 2025), v8 CGI (2025-05-26), MT940/MT942 v6.0
  (2023-08-01), Codification Annex (2026-03-02), CAMT v2 samples (PDF of
  2026-10-28), v8 sample, MT940 samples (PDF of 2025-08-18); Rabobank
  CAMT.053 v1.5.4 (February 2021, camt.053.001.02), transaction sort codes
  (February 2024), SWIFT FileAct samples (2024)
- Pin: the cache tree digest below; no URL is versioned, so the script
  refuses a fetch whose bytes moved
- Fetched: $fetched
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`.vendor-cache/$name/\`): \`$sha\`
- Licence: none granted. The ISO 20022 schemas fall under the ISO 20022
  terms of use; every bank document carries its bank's copyright or no terms
  at all, and the Betaalvereniging guide carries a disclaimer only. No copy
  is committed (mode \`cache\`).
- Samples are regression signals only; fixtures are synthetic and built to
  the descriptions.
- Not here: Qonto publishes no format description; the owner supplies the
  one Qonto sent (#48). bunq publishes none for its MT940 export. The
  MT940 descriptions of the other banks come with the MT940 reader.

## Files

$files

## Refresh

1. Re-run the script; when it refuses, it prints the hash of every file.
   Read what changed in the file whose hash moved.
2. Move the "Bank statement format sources" row of docs/VERSIONS.md to the
   new digest, re-run, and run \`scripts/checks/versions.sh\`.
PROV
say "$name: $(corpus_file_count ".vendor-cache/$name") files, digest $sha"
