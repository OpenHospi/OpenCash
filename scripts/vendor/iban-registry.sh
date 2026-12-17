#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/iban-registry.sh
#
# Records the SWIFT IBAN Registry, the per-country IBAN lengths and formats
# that ISO 13616 leaves to its registration authority, SUPPLIED BY THE OWNER:
# swift.com refuses automated clients, so the script downloads nothing.
#
# For every `SWIFT IBAN Registry ...` row of the "Integration corpora" table
# of docs/VERSIONS.md that pins a sha256, the owner downloads that release
# in a browser and places it in $OPENCASH_IBAN_REGISTRY_DIR; the script finds
# it there by its sha256 and copies it into the git-ignored
# .vendor-cache/iban-registry/. No reuse terms are known, so it is never
# committed. A row without a sha256 is withheld and awaits the owner.
#
# Usage:
#   scripts/vendor/iban-registry.sh          stamp PROVENANCE.md (reads
#                                            $OPENCASH_IBAN_REGISTRY_DIR when
#                                            set; never downloads)
#   scripts/vendor/iban-registry.sh --check  check PROVENANCE.md against the
#                                            rows and that no copy is in
#                                            docs/specs/iban-registry/
#
# Requires: shasum, awk.
#
# No specification governs this file: our own design (the supplied mode of
# .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/iban-registry"
cache=".vendor-cache/iban-registry"
prefix="SWIFT IBAN Registry"

# One line per row: `sha256-or-withheld item`.
pins() {
  local item pin sha
  while IFS= read -r item; do
    pin="$(corpus_pin_cell "$item")"
    sha="$(corpus_pin_field sha256 "$pin")"
    grep -qE '^[0-9a-f]{64}$' <<< "$sha" || sha="withheld"
    printf '%s %s\n' "$sha" "$item"
  done < <(corpus_pin_items "$prefix")
}

check() {
  local sha item path
  corpus_check_provenance "$dest"
  while read -r sha item; do
    grep -qF -- "- $item: $sha" "$dest/PROVENANCE.md" ||
      corpus_fail "$dest/PROVENANCE.md does not record '$item' as $sha"
    if [[ "$sha" != "withheld" && -d "$cache" ]]; then
      grep -qxF "$sha" < <(find "$cache" -type f -exec shasum -a 256 {} + | cut -d' ' -f1) ||
        corpus_fail "$cache holds no file that hashes to $sha for '$item'"
    fi
  done <<< "$(pins)"
  for path in "$dest"/*; do
    [[ "${path##*/}" = "PROVENANCE.md" ]] ||
      corpus_fail "$path is in the tree; the IBAN Registry is never committed"
  done
}

stamp() {
  local sha item found file
  : > "$tmp/rows.md"
  while read -r sha item; do
    found=""
    if [[ "$sha" != "withheld" && -n "${OPENCASH_IBAN_REGISTRY_DIR:-}" && -d "$OPENCASH_IBAN_REGISTRY_DIR" ]]; then
      while IFS= read -r -d '' file; do
        [[ "$(corpus_sha256 "$file")" = "$sha" ]] && found="$file"
      done < <(find "$OPENCASH_IBAN_REGISTRY_DIR" -type f -print0)
      [[ -n "$found" ]] || die "no file in \$OPENCASH_IBAN_REGISTRY_DIR hashes to $sha for '$item'"
      mkdir -p "$cache"
      cp "$found" "$cache/${found##*/}"
      say "'$item' cached as $cache/${found##*/}"
    fi
    printf -- '- %s: %s\n' "$item" "$sha" >> "$tmp/rows.md"
  done <<< "$(pins)"

  mkdir -p "$dest"
  {
    cat << 'PROV'
<!-- This file describes third-party material that the owner supplies; no
     copy of it is committed, and it keeps its upstream terms. -->

# Provenance: SWIFT IBAN Registry (supplied by the owner, cache only)

Recorded by `scripts/vendor/iban-registry.sh`. **No copy may be committed.**

- Source: SWIFT, the registration authority of ISO 13616, publishes the
  IBAN Registry (a PDF and a tab-separated TXT, one release a few times a
  year) at
  <https://www.swift.com/standards/data-standards/iban-international-bank-account-number>.
  The site answered automated clients with "SWIFT site off-line" (HTTP
  403) on 2026-12-17, so the owner downloads a release in a browser.
- What it is read for: the length and format of an IBAN per country, next
  to the mod-97 check of ISO 13616 (ISO 13616 itself is paid and cited by
  section only)
- Release: the TXT carries no release number; a row names the download
  date and the newest "Last update date" in the file.
- Licence: the swift.com terms of use could not be read, because the site
  answers automated clients with HTTP 403. No terms that allow
  redistribution are known, and the TXT names a contact person with an
  e-mail address per country, so it is cache only.

## Rows

PROV
    cat "$tmp/rows.md"
    cat << 'PROV'

## Refresh

1. Download the newest release (PDF and TXT) from the page above, put the
   sha256 of the TXT in the `SWIFT IBAN Registry` row with its release
   number and date.
2. Run `OPENCASH_IBAN_REGISTRY_DIR=<folder> scripts/vendor/iban-registry.sh`
   and `scripts/checks/versions.sh`.
PROV
  } > "$dest/PROVENANCE.md"
  say "$(grep -c "^- $prefix" "$dest/PROVENANCE.md") rows recorded"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "$dest (supplied by the owner)"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/iban-registry.sh [--check]" ;;
esac

corpus_require shasum awk

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

stamp
