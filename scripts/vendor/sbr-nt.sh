#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/sbr-nt.sh
#
# Fetches the Standard Business Reporting sources into the git-ignored
# .vendor-cache/sbr-nt/, CACHE ONLY: for every `SBR ...` row of the "Dutch
# fiscal and legal corpora" table of docs/VERSIONS.md, the file at the URL
# the row pins, verified against its sha256:
#
#   - the Nederlandse Taxonomie (NT) release packages from sbr-nl.nl, the
#     XBRL definitions of the OB and VPB aangifte (Belastingdienst) and the
#     KVK deponering, including the entry points for stichtingen and
#     organisaties-zonder-winststreven;
#   - the Referentie Grootboekschema (RGS) from referentiegrootboekschema.nl.
#
# The NT files say "Intellectual Property of the State of the Netherlands"
# and grant no licence, and RGS states none, so no copy is committed: only
# docs/specs/sbr-nt/PROVENANCE.md. See it for the terms as read.
#
# Usage:
#   scripts/vendor/sbr-nt.sh          fetch into .vendor-cache/sbr-nt/ and stamp
#   scripts/vendor/sbr-nt.sh --check  fetch nothing; check the PROVENANCE.md
#                                     against the rows, that no copy is in
#                                     docs/specs/sbr-nt/, and each cached
#                                     copy (when present) against its sha256
#
# Requires: curl, shasum, unzip.
#
# No specification governs this file: our own design (the cache mode of
# .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/sbr-nt"
cache=".vendor-cache/sbr-nt"
prefix="SBR "

# One line per pinned file: `file url sha256 item`, the file name the URL's
# last segment with its %20, %28 and %29 escapes made file-name safe.
pins() {
  local item pin url sha file
  while IFS= read -r item; do
    pin="$(corpus_pin_cell "$item")"
    url="$(awk '{ print $1; exit }' <<< "$pin")"
    case "$url" in
      https://www.sbr-nl.nl/sites/default/files/bestanden/taxonomie/*.zip) ;;
      https://www.referentiegrootboekschema.nl/sites/default/files/*.xlsx) ;;
      *) die "the '$item' row names no sbr-nl.nl taxonomy ZIP or RGS workbook: '$url'" ;;
    esac
    sha="$(corpus_pin_sha256 "$pin")"
    file="${url##*/}"
    file="${file//%20/_}"
    file="${file//%28/}"
    file="${file//%29/}"
    printf '%s %s %s %s\n' "$file" "$url" "$sha" "$item"
  done < <(corpus_pin_items "$prefix")
}

check() {
  local file url want item got path
  corpus_check_provenance "$dest"
  while read -r file url want item; do
    corpus_check_pin "$dest/PROVENANCE.md" "File $file" "$want"
    if [[ -f "$cache/$file" ]]; then
      got="$(corpus_sha256 "$cache/$file")"
      [[ "$got" = "$want" ]] || corpus_fail "$cache/$file hashes to $got, $corpus_matrix pins $want"
    fi
  done <<< "$(pins)"
  for path in "$dest"/*; do
    [[ "${path##*/}" = "PROVENANCE.md" ]] ||
      corpus_fail "$path is in the tree; the SBR sources are cache only, their copies belong in $cache/"
  done
}

fetch() {
  local file url want item got
  mkdir -p "$cache"
  : > "$tmp/files.md"
  while read -r file url want item; do
    say "$url"
    corpus_download "$url" "$tmp/$file" || die "download of $url failed"
    got="$(corpus_sha256 "$tmp/$file")"
    [[ "$got" = "$want" ]] || die "$file hashes to $got, the pin records $want; the publisher replaced it, read the new release and re-pin"
    unzip -tqq "$tmp/$file" > /dev/null || die "$file is not a readable ZIP or workbook"
    mv "$tmp/$file" "$cache/$file"
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    printf -- '- File %s: sha256 `%s` (%s; %s bytes)\n  <%s>\n' \
      "$file" "$got" "$item" "$(wc -c < "$cache/$file" | tr -d '[:space:]')" "$url" >> "$tmp/files.md"
  done <<< "$(pins)"

  rm -rf "$dest"
  mkdir -p "$dest"
  {
    cat << PROV
<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: Nederlandse Taxonomie and Referentie Grootboekschema (cache only)

Fetched by \`scripts/vendor/sbr-nt.sh\` into the git-ignored \`$cache/\`.
**No copy may be committed**: this file is the only part of the corpus in
the tree, and \`scripts/checks/versions.sh\` fails when a copy reaches it.

- Source: <https://www.sbr-nl.nl/werken-met-sbr/taxonomie/documentatie-nederlandse-taxonomie>
  (choose "NT21 SBR" or "NT20 SBR"), the same files the publisher serves
  unpacked at <https://www.nltaxonomie.nl/>; and the RGS Kennisbank,
  <https://www.referentiegrootboekschema.nl/definitieve-versie-rgs-39>
- Fetched: $fetched
- Why it is kept: OpenCash only reports and never files (owner decision,
  2026-12-14), so the NT serves only as the definition of the report
  structure: the OB and VPB aangifte entry points and the KVK entry point
  \`kvk-rpt-jaarverantwoording-2026-nlgaap-organisaties-zonder-winststreven\`.
  The ODB documentation of 2026-12-14 names NT21_20261209 for the OB
  aangifte over 2027 and the VPB aangifte over 2026 (NT20 for OB tijdvakken
  in 2026, whose rubrieken the vendored ODB package already carries, so
  NT20 and the "SBR Light" variant are not cached). RGS 3.9 (final,
  2026-12-11) is the reference chart of accounts whose codes OpenCash's
  accounts carry. The workbook maps no account onto the NT: the RGS site
  calls the Excel version "een laagdrempelige versie van de RGS Taxonomie
  (zonder de koppelingen met SBR)"
  (<https://www.referentiegrootboekschema.nl/softwareontwikkelaars/aan-de-slag>),
  and the mapping onto NT entry points is in the RGS Taxonomie only. The
  RGS Taxonomie for NT21 has no entry point for
  \`kvk-rpt-jaarverantwoording-2026-nlgaap-organisaties-zonder-winststreven\`
  (<https://www.nltaxonomie.nl/rgs/nt21/rgs/20261209.b/entrypoints/>), so
  the mapping from accounts to that entry point is OpenCash's own work.
- Licence: none granted. Every NT file opens with "This file is part of the
  Dutch Taxonomy (Nederlandse Taxonomie; NT) / Intellectual Property of the
  State of the Netherlands"; neither sbr-nl.nl nor nltaxonomie.nl states
  reuse terms (sbr-nl.nl has no copyright page; the CC0 notice of
  <https://www.logius.nl/copyright> covers logius.nl only), and the NT also
  carries the RJ taxonomy of the Raad voor de Jaarverslaggeving. The RGS
  workbook and site state no terms either. So, by the rule of
  \`.claude/rules/vendored-inputs.md\`, cache only: code may be generated
  from the cached files and cite element names and RGS codes, but no copy is
  committed. Size alone (about 150 MB zipped, 1.1 GB unpacked per NT SBR
  package) would also rule out committing the packages whole.

## Files

PROV
    cat "$tmp/files.md"
    cat << PROV

## Refresh

1. Read the sbr-nl.nl releasekalender and the ODB documentation for the
   NT release each aangifte stream uses, and the RGS Kennisbank for a new
   RGS version.
2. Move or add the \`$prefix...\` row with the file URL and its sha256, and
   read the terms again.
3. Run \`scripts/vendor/sbr-nt.sh\` and \`scripts/checks/versions.sh\`.
PROV
  } > "$dest/PROVENANCE.md"
  say "$(grep -c '^- File ' "$dest/PROVENANCE.md") files cached in $cache/"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "$dest (cache only) at the files $corpus_matrix pins"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/sbr-nt.sh [--check]" ;;
esac

corpus_require curl shasum unzip

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fetched="$(corpus_fetched)"

fetch
