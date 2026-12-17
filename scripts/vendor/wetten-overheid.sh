#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/wetten-overheid.sh
#
# Vendors the Dutch laws and regulations OpenCash implements into
# docs/specs/wetten-overheid/: for every `BWB BWBR...` row of the "Dutch
# fiscal and legal corpora" table of docs/VERSIONS.md, the one consolidated
# version (toestand) the row pins, as the XML the basiswettenbestand (BWB)
# repository of KOOP publishes at
#
#   https://repository.officiele-overheidspublicaties.nl/bwb/<id>/<toestand>/xml/<id>_<toestand>.xml
#
# A toestand is the text in force from one date (geldigheidsdatum) with a
# volgnummer (_0, _1, ...) for each later correction of that same date, so
# `<id>` + `<toestand>` names one text; the row's sha256 makes it immutable.
# Each fetch is also checked against the sha512 the publisher's own
# manifest.xml records for that toestand, and the run warns when the
# manifest shows the pinned toestand superseded (zichtdatum_eind) or a newer
# one in force: that is a pin bump to read and decide on, never automatic.
#
# Law text is free of copyright: Auteurswet art. 11 (vendored here as
# BWBR0001886) says "Er bestaat geen auteursrecht op wetten, besluiten en
# verordeningen, door de openbare macht uitgevaardigd". See PROVENANCE.md.
#
# Usage:
#   scripts/vendor/wetten-overheid.sh          fetch every pinned toestand and stamp
#   scripts/vendor/wetten-overheid.sh --check  fetch nothing; hash the vendored
#                                              XML against the rows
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

dest="docs/specs/wetten-overheid"
repo="https://repository.officiele-overheidspublicaties.nl/bwb"
prefix="BWB "

# One line per pinned toestand: `id toestand sha256 file`.
pins() {
  local item pin id toestand sha
  while IFS= read -r item; do
    pin="$(corpus_pin_cell "$item")"
    id="$(awk '{ print $1; exit }' <<< "$pin")"
    grep -qE '^BWB[RV][0-9]{7}$' <<< "$id" || die "the '$item' row names no BWB id: '$pin'"
    toestand="$(corpus_pin_field toestand "$pin")"
    grep -qE '^[0-9]{4}-[0-9]{2}-[0-9]{2}_[0-9]+$' <<< "$toestand" ||
      die "the '$item' row names no toestand (YYYY-MM-DD_N): '$pin'"
    # A text pinned at one toestand is `BWB <id>`; one pinned per tax year is
    # `BWB <id> <year>` (or `<year>-<month>` for a mid-year change), a row each.
    [[ "$item" = "$prefix$id" || "$item" =~ ^"$prefix$id "[0-9]{4}(-[0-9]{2})?$ ]] ||
      die "the '$item' row pins $id; the item must be '$prefix$id' or '$prefix$id <tax year>'"
    sha="$(corpus_pin_sha256 "$pin")"
    printf '%s %s %s %s\n' "$id" "$toestand" "$sha" "${id}_${toestand}.xml"
  done < <(corpus_pin_items "$prefix")
}

check() {
  local id toestand want file got path listed
  corpus_check_provenance "$dest"
  listed="$(pins)"
  [[ -n "$listed" ]] || die "$corpus_matrix has no '$prefix...' rows"
  while read -r id toestand want file; do
    if [[ -f "$dest/$file" ]]; then
      got="$(corpus_sha256 "$dest/$file")"
      [[ "$got" = "$want" ]] || corpus_fail "$dest/$file hashes to $got, $corpus_matrix pins $want"
    else
      corpus_fail "$dest/$file is missing"
    fi
    grep -qF "\`$file\` sha256 \`$want\`" "$dest/PROVENANCE.md" ||
      corpus_fail "$dest/PROVENANCE.md does not record $file at $want"
  done <<< "$listed"
  for path in "$dest"/*; do
    file="${path##*/}"
    [[ "$file" = "PROVENANCE.md" ]] && continue
    grep -qE " $file\$" <<< "$listed" || corpus_fail "$path is not pinned in $corpus_matrix"
  done
  corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
}

# The `<expression>` element of toestand $2 in the manifest $1, on one line.
manifest_expression() {
  awk -v RS='</expression>' -v label="<expression label=\"$2\">" 'index($0, label) { print substr($0, index($0, label)); exit }' "$1"
}

# The text of the first <$2> in the string $1.
xml_value() {
  sed -n "s:.*<$2>\\([^<]*\\)</$2>.*:\\1:p" <<< "$1" | head -n1
}

# Every toestand label of the manifest $1 whose geldigheid starts after $2
# and is still visible (zichtdatum_eind 9999-12-31): newer text to read.
manifest_newer() {
  awk -v RS='</expression>' -v after="$2" '
    match($0, /<expression label="[^"]+">/) {
      label = substr($0, RSTART + 19, RLENGTH - 21)
      if (index($0, "<zichtdatum_eind>9999-12-31</zichtdatum_eind>") && substr(label, 1, 10) > after) print label
    }' "$1"
}

fetch() {
  local id toestand want file url got manifest expr sha512 zicht title newer
  : > "$tmp/files.md"
  while read -r id toestand want file; do
    url="$repo/$id/$toestand/xml/$file"
    say "$url"
    corpus_download "$url" "$tmp/$file" || die "download of $url failed"
    got="$(corpus_sha256 "$tmp/$file")"
    [[ "$got" = "$want" ]] ||
      die "$file hashes to $got, the pin records $want; KOOP republished this toestand, read the change and re-pin"
    grep -qF "bwb-id=\"$id\"" "$tmp/$file" || die "$file does not carry bwb-id $id"

    manifest="$tmp/$id.manifest.xml"
    corpus_download "$repo/$id/manifest.xml" "$manifest" || die "download of the $id manifest failed"
    expr="$(manifest_expression "$manifest" "$toestand")"
    [[ -n "$expr" ]] || die "the $id manifest lists no toestand $toestand"
    sha512="$(xml_value "$expr" hashcode)"
    [[ "$sha512" = "$(shasum -a 512 "$tmp/$file" | cut -d' ' -f1)" ]] ||
      die "$file does not match the sha512 the $id manifest records"
    zicht="$(xml_value "$expr" zichtdatum_eind)"
    [[ "$zicht" = "9999-12-31" ]] ||
      say "warning: $id toestand $toestand is superseded (zichtdatum_eind $zicht); read the correction and re-pin"
    newer="$(manifest_newer "$manifest" "${toestand%_*}" | tr '\n' ' ')"
    [[ -z "$newer" ]] || say "warning: $id has newer toestanden: $newer(a pin bump to read, never automatic)"

    title="$(grep -oE '<citeertitel[^>]*>[^<]+' "$tmp/$file" | head -n1 | sed 's/.*>//; s/[[:space:]]*$//')"
    [[ -n "$title" ]] || die "$file carries no citeertitel"
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    printf -- '- %s, %s: `%s` sha256 `%s` (%s bytes; manifest sha512 matched; zichtdatum_eind %s)\n  <%s>\n' \
      "$title" "$id" "$file" "$got" "$(wc -c < "$tmp/$file" | tr -d '[:space:]')" "$zicht" "$url" >> "$tmp/files.md"
  done <<< "$(pins)"

  rm -rf "$dest"
  mkdir -p "$dest"
  while read -r id toestand want file; do
    cp "$tmp/$file" "$dest/$file"
  done <<< "$(pins)"
  digest="$(corpus_tree_digest "$dest")"

  {
    cat << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: Dutch laws and regulations (basiswettenbestand)

Vendored verbatim by \`scripts/vendor/wetten-overheid.sh\`. Never edit a file
here: change its \`BWB ...\` row in docs/VERSIONS.md and re-run the script.

- Source: the basiswettenbestand (BWB) repository of KOOP,
  <$repo/>, the XML behind <https://wetten.overheid.nl/>
- Pinned by: BWB id + toestand (geldigheidsdatum and volgnummer) + sha256,
  one row per text in the "Dutch fiscal and legal corpora" table of
  docs/VERSIONS.md; every file was also checked against the sha512 the
  publisher's \`manifest.xml\` records for that toestand
- Fetched: $fetched
- Files: $(corpus_file_count "$dest")
- Tree digest: \`$digest\`
- Licence: none is needed. Auteurswet art. 11 (BWBR0001886, vendored
  here), read on 2026-12-14: "Er bestaat geen auteursrecht op wetten,
  besluiten en verordeningen, door de openbare macht uitgevaardigd, noch op
  rechterlijke uitspraken en administratieve beslissingen." Every file here
  is such a wet, AMvB, ministeriële regeling or beleidsbesluit of a
  minister. The repository states no further terms for its XML wrapping;
  overheid.nl
  (<https://www.overheid.nl/informatie-hergebruiken>) offers the data for
  reuse through its open webservices. Only the publication in the
  Staatsblad or Staatscourant is authentic; these consolidations are KOOP's.

## Files

PROV
    cat "$tmp/files.md"
    cat << PROV

## Refresh (a pin bump per tax year or amendment)

1. Read <$repo/<id>/manifest.xml> (or the "wijzigingenoverzicht" tab on
   wetten.overheid.nl) for a new toestand. The script warns when one exists.
2. Read what changed against every rule in \`docs/rules-as-code.md\` and the
   code that cites the article, then move the row to the new toestand and
   its sha256. Keep an older toestand as its own row while a tax year that
   needs it is still open.
3. Run \`scripts/vendor/wetten-overheid.sh\` and \`scripts/checks/versions.sh\`.
PROV
  } > "$dest/PROVENANCE.md"
  say "$(corpus_file_count "$dest") toestanden vendored, tree digest $digest"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "$dest at the toestanden $corpus_matrix pins"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/wetten-overheid.sh [--check]" ;;
esac

corpus_require curl shasum awk sed

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fetched="$(corpus_fetched)"

fetch
