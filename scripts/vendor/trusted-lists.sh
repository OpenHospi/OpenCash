#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/trusted-lists.sh
#
# Vendors the EU member-state trusted lists (ETSI TS 119 612) the KvK extract
# check anchors on into docs/specs/trusted-lists/: for every `Trusted list
# <file>` row of docs/VERSIONS.md, the bytes its URL serves, verified against
# the row's sha256 and kept under that file name. A supervisory body serves
# only its current list, so the sha256 is the pin: a new list fails the run
# until a person reads what changed and re-pins.
#
# Usage:
#   scripts/vendor/trusted-lists.sh          fetch every pinned file and stamp
#   scripts/vendor/trusted-lists.sh --check  fetch nothing; hash the files
#                                            against the rows
#
# Requires: curl, shasum, awk.
#
# No specification governs this file: our own design (the vendoring rule of
# .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/trusted-lists"
prefix="Trusted list "

# One line per pinned file: `file url sha256`.
pins() {
  local item pin file url
  while IFS= read -r item; do
    file="${item#"$prefix"}"
    grep -qE '^[a-z0-9.-]+\.xml$' <<< "$file" || die "the '$item' row names no file"
    pin="$(corpus_pin_cell "$item")"
    url="$(awk '{ print $1; exit }' <<< "$pin")"
    grep -qE '^https://www\.rdi\.nl/' <<< "$url" || die "the '$item' row names no rdi.nl URL"
    printf '%s %s %s\n' "$file" "$url" "$(corpus_pin_sha256 "$pin")"
  done < <(corpus_pin_items "$prefix")
}

check() {
  local file url want got path listed
  corpus_check_provenance "$dest"
  listed="$(pins)"
  while read -r file url want; do
    if [[ ! -f "$dest/$file" ]]; then
      corpus_fail "$dest/$file is missing"
      continue
    fi
    got="$(corpus_sha256 "$dest/$file")"
    [[ "$got" = "$want" ]] || corpus_fail "$dest/$file hashes to $got, $corpus_matrix pins $want"
  done <<< "$listed"
  for path in "$dest"/*; do
    file="${path##*/}"
    [[ "$file" = "PROVENANCE.md" ]] && continue
    grep -qE "^$file " <<< "$listed" || corpus_fail "$path is not pinned in $corpus_matrix"
  done
  corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
}

fetch() {
  local file url want got
  : > "$tmp/files.md"
  mkdir -p "$tmp/out"
  while read -r file url want; do
    say "$url"
    corpus_download "$url" "$tmp/out/$file" || die "download of $url failed"
    got="$(corpus_sha256 "$tmp/out/$file")"
    [[ "$got" = "$want" ]] || die "$file hashes to $got, the pin records $want; the page changed, read it and re-pin"
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    printf -- '- `%s` sha256 `%s`\n  <%s>\n' "$file" "$got" "$url" >> "$tmp/files.md"
  done <<< "$(pins)"

  rm -rf "$dest"
  cp -R "$tmp/out" "$dest"
  digest="$(corpus_tree_digest "$dest")"
  cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: EU trusted lists

Vendored verbatim by \`scripts/vendor/trusted-lists.sh\`. Never edit a file
here: change its \`Trusted list ...\` row in docs/VERSIONS.md and re-run the
script.

- Fetched: $fetched
- Files: $(corpus_file_count "$dest")
- Tree digest: \`$digest\`
- Status: \`nl-tsl.xml\` is the Dutch trusted list (ETSI TS 119 612) of
  the Rijksinspectie Digitale Infrastructuur, the supervisory body under
  eIDAS art. 22, sequence number 81, issued 2026-12-16T15:00:00Z. Its XML
  signature is not checked; the sha256 a person pinned after reading the
  list is the trust.
- Licence: rdi.nl, "Voor deze website geldt de Creative Commons
  zero-verklaring (CC0 1.0)", read on 2026-12-18
  (<https://www.rdi.nl/copyright>).

## Files

PROV
  cat "$tmp/files.md" >> "$dest/PROVENANCE.md"
  cat >> "$dest/PROVENANCE.md" << 'PROV'

## Refresh

1. A new list fails the run: diff it against the vendored one for the
   services the check anchors on (the CA/QC services for seals that issue
   the KvK seal, the QTST services of its time-stamp), then move the row's
   sha256.
2. Run \`scripts/vendor/trusted-lists.sh\` and \`scripts/checks/versions.sh\`.
PROV
  say "$(corpus_file_count "$dest") files vendored, tree digest $digest"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "$dest at the files $corpus_matrix pins"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/trusted-lists.sh [--check]" ;;
esac

corpus_require curl shasum awk

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fetched="$(corpus_fetched)"

fetch
