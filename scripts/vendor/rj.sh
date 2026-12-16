#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/rj.sh
#
# Records the Richtlijnen voor de Jaarverslaggeving that speak to the
# jaarrekening of a vereniging, WITHHELD and not cited: RJ 640
# "Organisaties-zonder-winststreven" (RJ-bundel, middelgrote en grote
# rechtspersonen) and RJk C1 "Kleine organisaties-zonder-winststreven"
# (RJk-bundel, micro en kleine rechtspersonen). The Raad voor de
# Jaarverslaggeving publishes them through Wolters Kluwer behind a paid
# licence, so nothing is downloaded and no copy is committed or cached. The
# owner decided not to license them (2026-12-14); the jaarrekening follows BW
# Boek 2 Titel 9.
#
# For every `RJ ...` row of the "Dutch fiscal and legal corpora" table of
# docs/VERSIONS.md that pins a sha256, the owner may place the file they
# licensed in the directory $OPENCASH_RJ_DIR; the script then finds it by
# that sha256 and records its edition (mode `supplied`, read only). A row
# without a sha256 is withheld and awaits the owner.
#
# Usage:
#   scripts/vendor/rj.sh          stamp PROVENANCE.md (reads $OPENCASH_RJ_DIR
#                                 when set; never downloads)
#   scripts/vendor/rj.sh --check  check PROVENANCE.md against the rows and
#                                 that no copy is in docs/specs/rj/
#
# Requires: shasum, awk.
#
# No specification governs this file: our own design (the supplied and
# withheld modes of .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/rj"
prefix="RJ"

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
  done <<< "$(pins)"
  for path in "$dest"/*; do
    [[ "${path##*/}" = "PROVENANCE.md" ]] ||
      corpus_fail "$path is in the tree; the RJ texts are withheld and never committed"
  done
}

stamp() {
  local sha item found file
  : > "$tmp/rows.md"
  while read -r sha item; do
    found=""
    if [[ "$sha" != "withheld" && -n "${OPENCASH_RJ_DIR:-}" && -d "$OPENCASH_RJ_DIR" ]]; then
      while IFS= read -r -d '' file; do
        [[ "$(corpus_sha256 "$file")" = "$sha" ]] && found="$file"
      done < <(find "$OPENCASH_RJ_DIR" -type f -print0)
      [[ -n "$found" ]] || die "no file in \$OPENCASH_RJ_DIR hashes to $sha for '$item'"
      say "'$item' found as $found (read only; never copied)"
    fi
    printf -- '- %s: %s\n' "$item" "$sha" >> "$tmp/rows.md"
  done <<< "$(pins)"

  mkdir -p "$dest"
  {
    cat << 'PROV'
<!-- This file describes third-party material that is withheld; no copy of
     it is committed or cached, and it keeps its upstream terms. -->

# Provenance: Richtlijnen voor de Jaarverslaggeving (withheld)

Recorded by `scripts/vendor/rj.sh`. **No copy may be committed or cached.**
RJ 640 and RJk C1 are not licensed (owner, 2026-12-14) and are not cited;
the jaarrekening follows BW Boek 2 Titel 9 (`docs/specs/wetten-overheid/`).

- Source: the Raad voor de Jaarverslaggeving (<https://www.rjnet.nl/>). The
  Richtlijnen are published by Wolters Kluwer as the "Richtlijnen voor de
  Jaarverslaggeving voor middelgrote en grote rechtspersonen" (RJ-bundel)
  and "... voor micro- en kleine rechtspersonen" (RJk-bundel), in print and
  in the Inview platform, under a paid licence.
- Editions: editie 2026 applies to boekjaren beginning on or after
  2026-01-01; editie 2027 is available in Inview (secondary sources read
  on 2026-12-14).
- Licence: copyright of the RJ and its publisher; no reuse is granted.
  Mode withheld. Should the owner ever license a copy, its row records the
  sha256 and edition, the script finds it in `$OPENCASH_RJ_DIR` (mode
  supplied) and still never commits it.
- Machine-readable side: the NT21 taxonomy (cache only, see
  `docs/specs/sbr-nt/`) carries the RJ and KVK entry points for
  organisaties-zonder-winststreven, which give the line items without
  the guideline text.

## Rows

PROV
    cat "$tmp/rows.md"
    cat << 'PROV'

## Refresh

1. Nothing to refresh while the RJ is not licensed. A licensed edition
   would get its sha256 and edition in the `RJ ...` row, with
   `OPENCASH_RJ_DIR` set to the directory holding it.
2. Run `scripts/vendor/rj.sh` and `scripts/checks/versions.sh`.
PROV
  } > "$dest/PROVENANCE.md"
  say "$(grep -c '^- RJ' "$dest/PROVENANCE.md") rows recorded"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "$dest (withheld)"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/rj.sh [--check]" ;;
esac

corpus_require shasum awk

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

stamp
