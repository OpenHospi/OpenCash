#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/vies.sh
#
# Fetches the technical contract of VIES, the European Commission's VAT
# Information Exchange System that confirms a btw-identificatienummer
# (Verordening (EU) nr. 904/2010 art. 31, vendored by scripts/vendor/eur-lex.sh),
# into the git-ignored .vendor-cache/vies/, CACHE ONLY: for every `VIES ...`
# row of the "Dutch fiscal and legal corpora" table of docs/VERSIONS.md, the
# document at the URL the row pins, verified against its sha256 (the SOAP
# WSDL, its test WSDL and the OpenAPI 2.0 contract of the REST service).
#
# None of the documents states terms, and the VIES application shows its
# disclaimer only in a JavaScript page, so the right to commit a copy is
# not clear: cache only. See docs/specs/vies/PROVENANCE.md.
#
# Usage:
#   scripts/vendor/vies.sh          fetch into .vendor-cache/vies/ and stamp
#   scripts/vendor/vies.sh --check  fetch nothing; check the PROVENANCE.md
#                                   against the rows, that no copy is in
#                                   docs/specs/vies/, and each cached copy
#                                   (when present) against its sha256
#
# Requires: curl, shasum.
#
# No specification governs this file: our own design (the cache mode of
# .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/vies"
cache=".vendor-cache/vies"
prefix="VIES "

# One line per pinned document: `file url sha256`.
pins() {
  local item pin url sha
  while IFS= read -r item; do
    pin="$(corpus_pin_cell "$item")"
    url="$(awk '{ print $1; exit }' <<< "$pin")"
    case "$url" in
      https://ec.europa.eu/taxation_customs/vies/*.wsdl | https://ec.europa.eu/assets/taxud/vow-information/*.yaml) ;;
      *) die "the '$item' row names no VIES contract URL: '$url'" ;;
    esac
    sha="$(corpus_pin_sha256 "$pin")"
    printf '%s %s %s\n' "${url##*/}" "$url" "$sha"
  done < <(corpus_pin_items "$prefix")
}

check() {
  local file url want got path
  corpus_check_provenance "$dest"
  while read -r file url want; do
    corpus_check_pin "$dest/PROVENANCE.md" "File $file" "$want"
    if [[ -f "$cache/$file" ]]; then
      got="$(corpus_sha256 "$cache/$file")"
      [[ "$got" = "$want" ]] || corpus_fail "$cache/$file hashes to $got, $corpus_matrix pins $want"
    fi
  done <<< "$(pins)"
  for path in "$dest"/*; do
    [[ "${path##*/}" = "PROVENANCE.md" ]] ||
      corpus_fail "$path is in the tree; the VIES contract is cache only, its copy belongs in $cache/"
  done
}

fetch() {
  local file url want got
  mkdir -p "$cache"
  : > "$tmp/files.md"
  while read -r file url want; do
    say "$url"
    corpus_download "$url" "$tmp/$file" || die "download of $url failed"
    got="$(corpus_sha256 "$tmp/$file")"
    [[ "$got" = "$want" ]] || die "$file hashes to $got, the pin records $want; the Commission changed the contract, read it and re-pin"
    mv "$tmp/$file" "$cache/$file"
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    printf -- '- File %s: sha256 `%s` (%s bytes)\n  <%s>\n' \
      "$file" "$got" "$(wc -c < "$cache/$file" | tr -d '[:space:]')" "$url" >> "$tmp/files.md"
  done <<< "$(pins)"

  rm -rf "$dest"
  mkdir -p "$dest"
  {
    cat << PROV
<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: VIES btw-id validation contract (cache only)

Fetched by \`scripts/vendor/vies.sh\` into the git-ignored \`$cache/\`.
**No copy may be committed**: this file is the only part of the corpus in
the tree, and \`scripts/checks/versions.sh\` fails when a copy reaches it.

- Source: the VIES service of the European Commission (DG TAXUD),
  <https://ec.europa.eu/taxation_customs/vies/>: the SOAP service
  \`checkVatService\` (and \`checkVatTestService\` for tests) and the REST
  service the OpenAPI document \`swagger_publicVAT.yaml\` describes
- Fetched: $fetched
- What it is: the WSDL's own documentation, read on 2026-12-14: "The
  objective of this Internet site is to allow persons involved in the
  intra-Community supply of goods or of services to obtain confirmation of
  the validity of the VAT identification number of any specified person, in
  accordance to article 31 of Council Regulation (EC) No. 904/2010". VIES
  forwards each question to the member state's own register; it confirms a
  btw-id (\`NL\` + 9 digits + \`B\` + 2 digits), never an ob-nummer.
- Licence: none stated. Neither the WSDLs nor the OpenAPI document carry a
  notice; the VIES application shows its disclaimer only through
  JavaScript, which no automated client read on 2026-12-14. The Commission's
  general legal notice (<https://commission.europa.eu/legal-notice_en>)
  licenses "content owned by the EU on this website" under CC BY 4.0
  "Unless otherwise indicated", but it is not clear that it governs these
  service contracts, so by the rule of \`.claude/rules/vendored-inputs.md\`
  they are cache only. OPEN POINT: the owner may read the VIES disclaimer
  in a browser; if it confirms CC BY 4.0, move this corpus to vendored.

## Files

PROV
    cat "$tmp/files.md"
    cat << PROV

## Refresh

1. Fetch the three URLs above and compare; the REST contract is the one
   the Commission develops further.
2. Move the \`$prefix...\` rows to the new sha256.
3. Run \`scripts/vendor/vies.sh\` and \`scripts/checks/versions.sh\`.
PROV
  } > "$dest/PROVENANCE.md"
  say "$(grep -c '^- File ' "$dest/PROVENANCE.md") documents cached in $cache/"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "$dest (cache only) at the documents $corpus_matrix pins"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/vies.sh [--check]" ;;
esac

corpus_require curl shasum

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fetched="$(corpus_fetched)"

fetch
