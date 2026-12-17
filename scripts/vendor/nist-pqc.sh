#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/nist-pqc.sh
#
# Vendors the NIST standards OpenCash builds on into docs/specs/nist-pqc/,
# each the PDF NIST publishes: FIPS 203 (ML-KEM, the KEM half of the
# X25519MLKEM768 TLS key exchange), FIPS 204 (ML-DSA, the signatures), FIPS
# 205 (SLH-DSA, the hash-based fallback), SP 800-227 (Recommendations for
# Key-Encapsulation Mechanisms), IR 8547 (the transition to post-quantum
# cryptography), FIPS 197 and SP 800-38D (AES and GCM, the encryption at
# rest) and SP 800-63B-4 and 800-63C-4 (authenticators and federation). Each "NIST ...
# document" row of docs/VERSIONS.md pins the URL and the sha256 of the
# bytes; the script refuses a download that differs, which is how a revised
# edition (NIST keeps the same URL for an update) is noticed.
#
# Usage:
#   scripts/vendor/nist-pqc.sh          fetch and stamp
#   scripts/vendor/nist-pqc.sh --check  fetch nothing; hash every document
#                                       against its row
#
# Requires: curl, shasum.
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/nist-pqc"

# The rows this script vendors, one per document.
items=(
  "NIST FIPS 203 document"
  "NIST FIPS 204 document"
  "NIST FIPS 205 document"
  "NIST SP 800-227 document"
  "NIST IR 8547 document"
  "NIST FIPS 197 document"
  "NIST SP 800-38D document"
  "NIST SP 800-63B-4 document"
  "NIST SP 800-63C-4 document"
)

# The URL and sha256 the row $1 pins, as `url sha256`.
pinned() {
  local pin url
  pin="$(corpus_pin_cell "$1")"
  url="$(awk '{ print $1; exit }' <<< "$pin")"
  case "$url" in
    https://nvlpubs.nist.gov/nistpubs/*.pdf) ;;
    *) die "the $1 row names no nvlpubs.nist.gov PDF: '$url'" ;;
  esac
  printf '%s %s\n' "$url" "$(corpus_pin_sha256 "$pin")"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    named=""
    for item in "${items[@]}"; do
      read -r url want <<< "$(pinned "$item")"
      file="${url##*/}"
      named="${named}$file"$'\n'
      if [[ ! -f "$dest/$file" ]]; then
        corpus_fail "$dest/$file is missing"
        continue
      fi
      got="$(corpus_sha256 "$dest/$file")"
      [[ "$got" = "$want" ]] || corpus_fail "$dest/$file hashes to $got, $corpus_matrix pins $want"
      grep -F "| \`$file\` |" "$dest/PROVENANCE.md" | grep -F "\`$want\`" >/dev/null ||
        corpus_fail "$dest/PROVENANCE.md does not record $file at $want"
    done
    for path in "$dest"/*; do
      base="${path##*/}"
      [[ "$base" = "PROVENANCE.md" ]] && continue
      grep -qxF "$base" <<< "$named" || corpus_fail "$dest/$base is not pinned in $corpus_matrix"
    done
    corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
    corpus_check_done "${#items[@]} NIST documents at their checksums"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/nist-pqc.sh [--check]" ;;
esac

corpus_require curl shasum

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

declare -a rows=()
for item in "${items[@]}"; do
  read -r url want <<< "$(pinned "$item")"
  file="${url##*/}"
  say "$url"
  corpus_download "$url" "$tmp/$file" || die "download of $file failed"
  got="$(corpus_sha256 "$tmp/$file")"
  [[ "$got" = "$want" ]] || die "$file hashes to $got, the pin records $want; NIST revised it, read the new edition and re-pin"
  [[ "$(head -c 5 "$tmp/$file")" = "%PDF-" ]] || die "$file is not a PDF"
  rows+=("| ${item% document} | \`$file\` | <$url> | \`$got\` |")
done

rm -rf "$dest"
mkdir -p "$dest"
for item in "${items[@]}"; do
  read -r url _ <<< "$(pinned "$item")"
  cp "$tmp/${url##*/}" "$dest/"
done
fetched="$(corpus_fetched)"
digest="$(corpus_tree_digest "$dest")"
files="$(corpus_file_count "$dest")"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: the NIST cryptography and digital identity standards

Vendored verbatim by \`scripts/vendor/nist-pqc.sh\` from NIST's publication
server, each the PDF the publication's DOI resolves to. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Fetched: $fetched
- Files: $files
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`
- Editions: FIPS 203, FIPS 204 and FIPS 205 as published 2024-08-13 (the
  only editions on 2026-12-14; their CSRC pages list errata for a future
  update, which is not yet published); SP 800-227 as published in
  September 2025 (final); IR 8547 final (October 2026); FIPS 197 with its
  update 1 (May 2023); SP 800-38D (November 2007); SP 800-63B-4 and
  SP 800-63C-4 (July 2025)
- Licence: works of NIST employees, not subject to copyright in the United
  States (17 U.S.C. 105). SP 800-227 states it itself: "This publication may
  be used by nongovernmental organizations on a voluntary basis and is not
  subject to copyright in the United States. Attribution would, however, be
  appreciated by NIST." NIST's "Copyright, Fair Use, and Licensing
  Statements for SRD, Data, Software, and Technical Series Publications"
  (<https://www.nist.gov/open/copyright-fair-use-and-licensing-statements-srd-data-software-and-technical-series-publications>),
  read on 2026-12-14, says for the Technical Series: "Works authored by NIST
  employees are not subject to Copyright protection within the United
  States; foreign rights are reserved. To the extent NIST may assert rights
  outside of the United States, the public is granted the non-exclusive,
  perpetual, paid-up, royalty-free, worldwide right to reprint works in all
  formats including print, electronically, and online, and in all
  subsequent editions, and derivative works." Each file is the whole
  publication, unmodified; the attribution is this file: the material is
  NIST's, republished courtesy of the National Institute of Standards and
  Technology.

| Document | File | Source | sha256 |
|---|---|---|---|
$(printf '%s\n' "${rows[@]}")

## Refresh

1. Read the CSRC page of each publication
   (<https://csrc.nist.gov/pubs/fips/203/final> and the like) for a revised
   edition, and <https://csrc.nist.gov/publications/fips> for a new one.
2. Move the "NIST ... document" row of docs/VERSIONS.md to its URL and
   sha256 (a new document is a new row and a new entry in the script).
3. Run \`scripts/vendor/nist-pqc.sh\` and \`scripts/checks/versions.sh\`.
PROV

say "$files documents, tree digest $digest"
