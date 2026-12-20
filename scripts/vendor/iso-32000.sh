#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/iso-32000.sh
#
# Fetches Adobe's copy of ISO 32000-1:2008 (PDF 1.7) into the git-ignored
# .vendor-cache/, CACHE ONLY: the "ISO 32000-1 document" row of
# docs/VERSIONS.md pins the URL and sha256, and only
# docs/specs/iso-32000/PROVENANCE.md is committed. The copy's notice reserves
# reproduction to ISO (see the PROVENANCE.md).
#
# Usage:
#   scripts/vendor/iso-32000.sh          fetch into .vendor-cache/ and stamp
#   scripts/vendor/iso-32000.sh --check  fetch nothing; check the PROVENANCE.md
#                                        against the row, that no copy is in
#                                        docs/specs/iso-32000/, and the cached
#                                        copy (when present) against its sha256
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

dest="docs/specs/iso-32000"
cache=".vendor-cache/iso-32000"
item="ISO 32000-1 document"

pin="$(corpus_pin_cell "$item")"
url="$(awk '{ print $1; exit }' <<< "$pin")"
want="$(corpus_pin_sha256 "$pin")"
[[ "$url" = https://opensource.adobe.com/dc-acrobat-sdk-docs/pdfstandards/PDF32000_2008.pdf ]] ||
  die "the $item row names '$url', not Adobe's ISO 32000-1 copy"
file="${url##*/}"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    corpus_check_pin "$dest/PROVENANCE.md" sha256 "$want"
    for path in "$dest"/*; do
      [[ "${path##*/}" = "PROVENANCE.md" ]] ||
        corpus_fail "$path is in the tree; $item is cache only, its copy belongs in $cache/"
    done
    if [[ -f "$cache/$file" ]]; then
      got="$(corpus_sha256 "$cache/$file")"
      [[ "$got" = "$want" ]] || corpus_fail "$cache/$file hashes to $got, $corpus_matrix pins $want"
    fi
    corpus_check_done "$dest (cache only) at $want"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/iso-32000.sh [--check]" ;;
esac

corpus_require curl shasum

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

say "$url"
corpus_download "$url" "$tmp/$file" || die "download of $file failed"
got="$(corpus_sha256 "$tmp/$file")"
[[ "$got" = "$want" ]] || die "$file hashes to $got, the pin records $want; Adobe replaced it, read the new copy and re-pin"
[[ "$(head -c 5 "$tmp/$file")" = "%PDF-" ]] || die "$file is not a PDF"

mkdir -p "$cache"
cp "$tmp/$file" "$cache/$file"
rm -rf "$dest"
mkdir -p "$dest"
fetched="$(corpus_fetched)"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: ISO 32000-1:2008, Adobe's copy (cache only)

Fetched by \`scripts/vendor/iso-32000.sh\` into the git-ignored
\`$cache/\`. **No copy may be committed**: this file is the only part of
the corpus in the tree, and \`scripts/checks/versions.sh\` fails when a copy
reaches it.

- Source: <$url>
- Edition: "PDF 32000-1:2008, First Edition 2008-7-1, Document management —
  Portable document format — Part 1: PDF 1.7". Its notice says: "The
  technical material is identical between this version and the ISO
  Standard; the page and sections numbers are also preserved."
- Fetched: $fetched
- sha256: \`$got\`
- Cached as: \`$cache/$file\`
- Licence: none granted. The copy's Copyright Notice says it "is being made
  available from the web site of Adobe Systems Incorporated ... under
  agreement with ISO", is "copyright by Adobe Systems Incorporated through
  an agreement with ISO who is the copyright owner", and "Requests for
  permission to reproduce this document for any purpose should be arranged
  with ISO." So cache only, by the rule of
  \`.claude/rules/vendored-inputs.md\`. Cite it as ISO 32000-1 with the
  section, table or algorithm.
- Why not ISO 32000-2: every PDF rule OpenCash relies on is in ISO
  32000-1; ISO 32000-2 is free only behind a registration whose terms
  forbid redistribution (#817).

## Refresh

1. Run \`scripts/vendor/iso-32000.sh\`; when it refuses, Adobe replaced the
   file. Read the change and its notice again.
2. Move the "$item" row of docs/VERSIONS.md to the new sha256, re-run, and
   run \`scripts/checks/versions.sh\`.
PROV

say "$file cached, sha256 $got"
