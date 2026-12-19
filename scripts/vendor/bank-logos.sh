#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/bank-logos.sh
#
# Vendors the logo of each bank that serves verenigingen, shown next to a bank
# account recognised by the bank code of its Dutch IBAN (owner, 2026-12-19,
# #911). Every `Bank logo ...` row of docs/VERSIONS.md pins one file the bank
# publishes itself: the URL, the name it is saved under (`file`), the member
# of a zip archive where the bank publishes one (`member`), and the sha256 of
# the logo. The bytes are kept verbatim, so the logo is never altered.
#
# Usage:
#   scripts/vendor/bank-logos.sh          fetch every pinned logo
#   scripts/vendor/bank-logos.sh --check  fetch nothing; check the files and
#                                         PROVENANCE.md against the rows
#
# Requires: curl, unzip, shasum, awk (the fetch); shasum and awk (the check).
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

# A neutral client name with no personal data in it; corpus_curl sends it.
# shellcheck disable=SC2034 # read by corpus_curl in the library
corpus_ua="opencash-check"
dest="resources/images/vendor/bank-logos"
prefix="Bank logo "

# One line per row: `sha256 file url member-or-dash item`.
pins() {
  local item pin url file member sha
  while IFS= read -r item; do
    pin="$(corpus_pin_cell "$item")"
    url="$(awk '{ print $1; exit }' <<< "$pin")"
    [[ "$url" = https://* ]] || die "the '$item' row opens with no https URL: '$url'"
    file="$(corpus_pin_field file "$pin")"
    [[ "$file" =~ ^[a-z0-9-]+\.(svg|png|ico)$ ]] || die "the '$item' row names no file: '$file'"
    member="$(corpus_pin_field member "$pin")"
    sha="$(corpus_pin_sha256 "$pin")"
    printf '%s %s %s %s %s\n' "$sha" "$file" "$url" "${member:--}" "$item"
  done < <(corpus_pin_items "$prefix")
}

check() {
  local sha file url member item got path
  local -a named=()
  corpus_check_provenance "$dest"
  while read -r sha file url member item; do
    named+=("$file")
    if [[ -f "$dest/$file" ]]; then
      got="$(corpus_sha256 "$dest/$file")"
      [[ "$got" = "$sha" ]] || corpus_fail "$dest/$file hashes to $got, $corpus_matrix pins $sha for '$item'"
    else
      corpus_fail "$dest/$file of '$item' is missing"
    fi
    grep -qF -- "- $item: $url, \`$file\`, sha256 \`$sha\`" "$dest/PROVENANCE.md" ||
      corpus_fail "$dest/PROVENANCE.md does not record '$item' as $url, $file, $sha"
  done <<< "$(pins)"
  for path in "$dest"/*; do
    file="${path##*/}"
    [[ "$file" = "PROVENANCE.md" ]] && continue
    [[ " ${named[*]} " = *" $file "* ]] || corpus_fail "$path is named by no '$prefix' row"
  done
}

fetch() {
  local sha file url member item got
  : > "$tmp/rows.md"
  mkdir -p "$tmp/out"
  while read -r sha file url member item; do
    say "$item: $url"
    corpus_download "$url" "$tmp/download" || die "download of $url failed"
    if [[ "$member" != "-" ]]; then
      rm -rf "$tmp/zip"
      unzip -q "$tmp/download" "$member" -d "$tmp/zip" || die "$url has no member $member"
      mv "$tmp/zip/$member" "$tmp/download"
    fi
    got="$(corpus_sha256 "$tmp/download")"
    [[ "$got" = "$sha" ]] || die "$item hashes to $got, the pin records $sha"
    mv "$tmp/download" "$tmp/out/$file"
    printf -- '- %s: %s, %s%s%s, sha256 %s%s%s\n' "$item" "$url" '`' "$file" '`' '`' "$sha" '`' >> "$tmp/rows.md"
  done <<< "$(pins)"

  rm -rf "$dest"
  mkdir -p "$dest"
  cp "$tmp/out/"* "$dest/"
  fetched="$(corpus_fetched)"
  {
    cat << PROV
<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->
<!-- This file describes third-party material; each logo stays the trade mark of its bank. -->

# Provenance: bank logos

Fetched verbatim by \`scripts/vendor/bank-logos.sh\`. Never edit a logo; move
its row in docs/VERSIONS.md and re-run the script.

- Fetched: $fetched
- What it is for: the logo next to a bank account of the vereniging, picked
  by the bank code of its Dutch IBAN (\`resources/js/components/bank-logo.tsx\`)
- Terms: each logo is a trade mark of its bank, and no bank grants a licence.
  OpenCash shows it only to identify the bank that holds an account,
  unaltered, which Directive (EU) 2015/2436 art. 14(1)(c) and BVIE art. 2.23
  allow as referential use (owner decision of 2026-12-19 on #911).
- Source: the bank's own brand page where it has one, otherwise the icon its
  own website serves.

## Logos

PROV
    cat "$tmp/rows.md"
    cat << 'PROV'

## Refresh

1. Open the bank's site, find the file it serves now, and read what changed.
2. Move the `Bank logo` row of docs/VERSIONS.md to the new URL and sha256,
   then run this script and `scripts/checks/versions.sh`.
PROV
  } > "$dest/PROVENANCE.md"
  say "$(grep -c "^- $prefix" "$dest/PROVENANCE.md") logos in $dest"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "$dest"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/bank-logos.sh [--check]" ;;
esac

corpus_require curl unzip shasum awk

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

fetch
