#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/eu-countries.sh
#
# Vendors the Publications Office's "Countries and territories" authority
# table (EU Vocabularies) in its XML distribution. It marks the member states
# of the European Union with their protocol order and gives each its ISO 3166
# alpha-2 code and the code of the Interinstitutional Style Guide (EL for
# Greece), the prefixes of btw identification numbers under Richtlijn
# 2006/112/EG art. 215. The "EU countries and territories table" row of
# docs/VERSIONS.md pins the Cellar URL, the table version and the sha256; the
# URL serves the newest version, so a new version fails the fetch until the
# row moves. Reuse under Decision 2011/833/EU, so the file is committed.
#
# Usage:
#   scripts/vendor/eu-countries.sh          fetch and write the table
#   scripts/vendor/eu-countries.sh --check  fetch nothing; check the file and
#                                           its PROVENANCE.md against the row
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

dest="docs/specs/eu-vocabularies"
file="countries.xml"
item="EU countries and territories table"

pin="$(corpus_pin_cell "$item")"
url="$(awk '{ print $1; exit }' <<< "$pin")"
version="$(corpus_pin_field version "$pin")"
want="$(corpus_pin_sha256 "$pin")"
[[ "$url" =~ ^https://publications\.europa\.eu/resource/cellar/07ed8d46-2b56-11e7-9412-01aa75ed71a1\.[0-9]{4}\.[0-9]{2}/DOC_1$ ]] ||
  die "the $item row names no Cellar manifestation of the country table: '$url'"
[[ "$version" =~ ^[0-9]{8}-[0-9]+$ ]] || die "the $item row names no table version: '$version'"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    corpus_check_pin "$dest/PROVENANCE.md" Source "$url"
    corpus_check_pin "$dest/PROVENANCE.md" Version "$version"
    corpus_check_pin "$dest/PROVENANCE.md" sha256 "$want"
    got="$(corpus_sha256 "$dest/$file")"
    [[ "$got" = "$want" ]] || corpus_fail "$dest/$file hashes to $got, $corpus_matrix pins $want"
    corpus_check_done "$dest at $version"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/eu-countries.sh [--check]" ;;
esac

corpus_require curl shasum awk

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

say "$url"
corpus_download "$url" "$tmp/$file" || die "download of $url failed"
got="$(corpus_sha256 "$tmp/$file")"
[[ "$got" = "$want" ]] ||
  die "$file hashes to $got, the pin records $want; the Publications Office published a new version, read it and re-pin"
grep -qF "version=\"$version\"" <(head -c 1024 "$tmp/$file") || die "$file is not version $version of the table"

rm -rf "$dest"
mkdir -p "$dest"
cp "$tmp/$file" "$dest/$file"
fetched="$(corpus_fetched)"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes third-party material; it keeps its upstream terms. -->

# Provenance: EU Vocabularies, Countries and territories

Fetched verbatim by \`scripts/vendor/eu-countries.sh\`. Never edit it; move the
pin and re-run the script.

- Source: $url (the XML distribution of
  <http://publications.europa.eu/resource/authority/country>, Publications
  Office of the European Union)
- Version: $version
- Fetched: $fetched
- sha256: \`$want\` (\`$file\`)
- Licence: reuse under Commission Decision 2011/833/EU (vendored in
  \`docs/specs/eur-lex/32011D0833.nl.xhtml\`), the licence data.europa.eu
  names for every distribution of the table; art. 6 asks that the source is
  acknowledged.
- Use: a record with a \`protocol.order\` of \`EU-01\` to \`EU-27\` is a member
  state of the European Union; its \`code-3166-1-alpha-2\` and its
  \`op-styleguide\` code (EL for Greece) are the prefixes Richtlijn
  2006/112/EG art. 215 allows for a btw identification number.

## Refresh

1. The URL always serves the newest version, so the script refuses once the
   Publications Office publishes another. Read what changed in the member
   states, then move the "$item" row of docs/VERSIONS.md to the new version
   and sha256.
2. Run this script, \`scripts/checks/versions.sh\` and the test of the btw
   prefixes in \`src/models/booking/tests.rs\`.
PROV

say "$dest/$file, version $version, sha256 $want"
