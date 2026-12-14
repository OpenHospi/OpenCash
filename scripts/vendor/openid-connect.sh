#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/openid-connect.sh
#
# Vendors the OpenID Connect Final Specifications OpenCash implements as a
# relying party, each into its own tree under docs/specs/: Core 1.0
# (openid-connect-core/), Discovery 1.0 (openid-connect-discovery/),
# RP-Initiated Logout 1.0 (openid-connect-rpinitiated/) and Back-Channel
# Logout 1.0 (openid-connect-backchannel/). Each is the edition its
# "OpenID Connect ... document" row of docs/VERSIONS.md pins (an errata set
# or the final), from its own immutable URL, verified against the recorded
# sha256.
# The script also reads the unversioned URL the OpenID Foundation serves the
# current edition at and refuses the run when it no longer carries the same
# bytes, because that is a new errata set to re-pin.
#
# Usage:
#   scripts/vendor/openid-connect.sh          fetch and stamp all four
#   scripts/vendor/openid-connect.sh --check  fetch nothing; hash every
#                                             document against its row
#
# Requires: curl, shasum.
#
# No specification governs this file: our own design, ported from the SMART
# on openEHR launcher.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

site="https://openid.net/specs"

# The notice of Appendix C (Core) and Appendix B (the others), quoted from
# the documents; the script refuses a document that no longer carries it.
grant="The OpenID Foundation (OIDF) grants to any Contributor, developer, implementer, or other interested party a non-exclusive, royalty free, worldwide copyright license to reproduce, prepare derivative works from, distribute, perform and display, this Implementers Draft or Final Specification solely for the purposes of (i) developing specifications, and (ii) implementing Implementers Drafts and Final Specifications based on such documents, provided that attribution be made to the OIDF as the source of the material, but that such attribution does not indicate an endorsement by the OIDF."

# The file and sha256 the row $1 pins, as `file sha256`.
pinned() {
  local pin file
  pin="$(corpus_pin_cell "$1")"
  file="$(awk '{ print $1; exit }' <<< "$pin")"
  printf '%s %s\n' "$file" "$(corpus_pin_sha256 "$pin")"
}

check_one() {
  local slug="$1" item="$2" dest="docs/specs/$1" file want got path
  read -r file want <<< "$(pinned "$item")"
  corpus_check_provenance "$dest"
  if [[ -f "$dest/$file" ]]; then
    got="$(corpus_sha256 "$dest/$file")"
    [[ "$got" = "$want" ]] || corpus_fail "$dest/$file hashes to $got, $corpus_matrix pins $want"
  else
    corpus_fail "$dest/$file is missing"
  fi
  corpus_check_pin "$dest/PROVENANCE.md" sha256 "$want"
  for path in "$dest"/*; do
    case "${path##*/}" in
      PROVENANCE.md | "$file") ;;
      *) corpus_fail "$path is not pinned in $corpus_matrix" ;;
    esac
  done
  [[ "$slug" = "${file%%-1_0-*}" ]] || corpus_fail "$item pins $file, which is not $slug"
}

fetch_one() {
  local slug="$1" item="$2" title="$3" appendix="$4" dest="docs/specs/$1"
  local file want got current dated text year
  read -r file want <<< "$(pinned "$item")"
  current="$slug-1_0.html"
  case "$file" in
    "$slug"-1_0-*.html) ;;
    *) die "the $item row names no pinned edition of $slug: '$file'" ;;
  esac
  say "$site/$file"
  corpus_download "$site/$file" "$tmp/$file" || die "download of $file failed"
  got="$(corpus_sha256 "$tmp/$file")"
  [[ "$got" = "$want" ]] || die "$file hashes to $got, the pin records $want"
  corpus_download "$site/$current" "$tmp/$current" || die "download of $current failed"
  cmp -s "$tmp/$file" "$tmp/$current" ||
    die "$current no longer carries the bytes of $file: a newer edition is published, re-pin"
  dated="$(grep -oE '(January|February|March|April|May|June|July|August|September|October|November|December) [0-9]{1,2}, [0-9]{4}' "$tmp/$file" | head -n1)"
  [[ -n "$dated" ]] || die "$file carries no date line"
  text="$(sed 's/<[^>]*>//g' "$tmp/$file" | tr -s ' \t\n' '   ')"
  grep -qF "$grant" <<< "$text" || die "$file no longer carries the notice this script quotes; read it and record the new terms"
  year="$(grep -oE 'Copyright \(c\) [0-9]{4} The OpenID Foundation' <<< "$text" | head -n1 | grep -oE '[0-9]{4}')"
  [[ -n "$year" ]] || die "$file carries no OpenID Foundation copyright line"

  rm -rf "$dest"
  mkdir -p "$dest"
  cp "$tmp/$file" "$dest/$file"

  cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: $title

Vendored verbatim by \`scripts/vendor/openid-connect.sh\`. Never edit the file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Source: <$site/$file>, the edition's own immutable URL
- Edition: the one dated $dated, the edition the unversioned
  <$site/$current> served when fetched (the script checks the two are
  byte-identical)
- Fetched: $fetched
- sha256: \`$got\`
- Licence: the specification's $appendix, Notices: "Copyright (c) $year The
  OpenID Foundation. $grant" This copy exists to implement the
  specification, and the attribution is this file: the material is the
  OpenID Foundation's.

## Refresh

1. Read <https://openid.net/developers/specs/> and <$site/$current> for a
   newer errata edition or a new final.
2. Move the "$item" row of docs/VERSIONS.md to its file name and sha256.
3. Run \`scripts/vendor/openid-connect.sh\` and
   \`scripts/checks/versions.sh\`.
PROV
  say "$file dated $dated, sha256 $got"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check_one openid-connect-core "OpenID Connect Core 1.0 document"
    check_one openid-connect-discovery "OpenID Connect Discovery 1.0 document"
    check_one openid-connect-rpinitiated "OpenID Connect RP-Initiated Logout 1.0 document"
    check_one openid-connect-backchannel "OpenID Connect Back-Channel Logout 1.0 document"
    corpus_check_done "OpenID Connect Core, Discovery, RP-Initiated and Back-Channel Logout at their checksums"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/openid-connect.sh [--check]" ;;
esac

corpus_require curl shasum

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fetched="$(corpus_fetched)"

fetch_one openid-connect-core "OpenID Connect Core 1.0 document" \
  "OpenID Connect Core 1.0" "Appendix C"
fetch_one openid-connect-discovery "OpenID Connect Discovery 1.0 document" \
  "OpenID Connect Discovery 1.0" "Appendix B"
fetch_one openid-connect-rpinitiated "OpenID Connect RP-Initiated Logout 1.0 document" \
  "OpenID Connect RP-Initiated Logout 1.0" "Appendix B"
fetch_one openid-connect-backchannel "OpenID Connect Back-Channel Logout 1.0 document" \
  "OpenID Connect Back-Channel Logout 1.0" "Appendix B"
