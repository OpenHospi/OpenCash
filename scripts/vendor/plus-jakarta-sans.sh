#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/plus-jakarta-sans.sh
#
# Vendors the Regular and Bold faces of Plus Jakarta Sans, the brand typeface,
# with the font's licence, for the PDFs OpenCash writes itself (the legal texts
# the acceptance mail attaches). The "Plus Jakarta Sans" row of
# docs/VERSIONS.md pins the commit of tokotype/PlusJakartaSans the brand
# lockup was outlined from and the sha256 of each file. The SIL Open Font
# License 1.1 allows bundling and embedding the font with software, so the
# files are committed verbatim beside OFL.txt.
#
# Usage:
#   scripts/vendor/plus-jakarta-sans.sh          fetch the three files
#   scripts/vendor/plus-jakarta-sans.sh --check  fetch nothing; check the files
#                                                and PROVENANCE.md against the row
#
# Requires: curl, shasum (the fetch); shasum and awk (the check).
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="assets/brand/fonts"
item="Plus Jakarta Sans"

pin="$(corpus_pin_cell "$item")"
repo="$(corpus_pin_repo "$pin")"
commit="$(corpus_pin_commit "$pin")"
base="https://raw.githubusercontent.com/$repo/$commit"
# One line per file: `path-upstream sha256`.
files="fonts/ttf/PlusJakartaSans-Regular.ttf $(corpus_pin_field regular "$pin")
fonts/ttf/PlusJakartaSans-Bold.ttf $(corpus_pin_field bold "$pin")
OFL.txt $(corpus_pin_field ofl "$pin")"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    corpus_check_pin "$dest/PROVENANCE.md" Commit "$commit"
    while read -r path want; do
      file="${path##*/}"
      got="$(corpus_sha256 "$dest/$file" 2> /dev/null || true)"
      [[ "$got" = "$want" ]] || corpus_fail "$dest/$file hashes to '$got', $corpus_matrix pins $want"
    done <<< "$files"
    corpus_check_done "$dest at $commit"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/plus-jakarta-sans.sh [--check]" ;;
esac

corpus_require curl shasum

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

list=""
while read -r path want; do
  file="${path##*/}"
  say "$base/$path"
  corpus_download "$base/$path" "$tmp/$file" || die "download of $base/$path failed"
  got="$(corpus_sha256 "$tmp/$file")"
  [[ "$got" = "$want" ]] || die "$path hashes to $got, the pin records $want"
  list+="- \`$file\` sha256 \`$want\`, from <$base/$path>"$'\n'
done <<< "$files"

rm -rf "$dest"
mkdir -p "$dest"
cp "$tmp"/*.ttf "$tmp/OFL.txt" "$dest/"
fetched="$(corpus_fetched)"

cat > "$dest/PROVENANCE.md" << PROV
<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->
<!-- This file describes third-party material; the fonts keep the SIL Open Font License 1.1. -->

# Provenance: Plus Jakarta Sans

Fetched verbatim by \`scripts/vendor/plus-jakarta-sans.sh\`. Never edit it; move the
pin and re-run the script.

- Source: <https://github.com/$repo>
- Commit: \`$commit\`
- Fetched: $fetched
- Licence: SIL Open Font License 1.1, Copyright 2020 The Plus Jakarta Sans
  Project Authors (\`OFL.txt\`); it allows embedding the font in documents.

${list}
## Refresh

1. Move the "$item" row of docs/VERSIONS.md to the new commit and the sha256 of
   each file, then run this script and \`scripts/checks/versions.sh\`.
2. Look at a legal text PDF (\`src/legal_pdf.rs\`) before and after.
PROV

say "$dest at $commit"
