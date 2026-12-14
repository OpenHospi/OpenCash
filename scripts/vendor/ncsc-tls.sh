#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/ncsc-tls.sh
#
# Fetches the NCSC-NL "Transport Layer Security (TLS) Beveiligingsrichtlijnen"
# (the Dutch government's TLS guidelines) into the git-ignored .vendor-cache/,
# CACHE ONLY: the "NCSC-NL TLS guidelines document" row of docs/VERSIONS.md
# pins the URL and sha256 of the edition, and only
# docs/specs/ncsc-tls/PROVENANCE.md is committed. ncsc.nl places its content
# under CC0 but excepts logos, and the PDF carries the NCSC logo on its cover,
# so the right to commit a verbatim copy is not clear (see the PROVENANCE.md).
#
# Usage:
#   scripts/vendor/ncsc-tls.sh          fetch into .vendor-cache/ and stamp
#   scripts/vendor/ncsc-tls.sh --check  fetch nothing; check the PROVENANCE.md
#                                       against the row, that no copy is in
#                                       docs/specs/ncsc-tls/, and the cached
#                                       copy (when present) against its sha256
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

dest="docs/specs/ncsc-tls"
cache=".vendor-cache/ncsc-tls"
item="NCSC-NL TLS guidelines document"

pin="$(corpus_pin_cell "$item")"
url="$(awk '{ print $1; exit }' <<< "$pin")"
want="$(corpus_pin_sha256 "$pin")"
case "$url" in
  https://www.ncsc.nl/*.pdf) ;;
  *) die "the $item row names no ncsc.nl PDF: '$url'" ;;
esac
# The upstream name with its %20 escapes made file-name safe.
file="${url##*/}"
file="${file//%20/_}"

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
  *) die "usage: scripts/vendor/ncsc-tls.sh [--check]" ;;
esac

corpus_require curl shasum

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

say "$url"
corpus_download "$url" "$tmp/$file" || die "download of $file failed"
got="$(corpus_sha256 "$tmp/$file")"
[[ "$got" = "$want" ]] || die "$file hashes to $got, the pin records $want; NCSC replaced it, read the new edition and re-pin"
[[ "$(head -c 5 "$tmp/$file")" = "%PDF-" ]] || die "$file is not a PDF"

mkdir -p "$cache"
cp "$tmp/$file" "$cache/$file"
rm -rf "$dest"
mkdir -p "$dest"
fetched="$(corpus_fetched)"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: NCSC-NL TLS guidelines (cache only)

Fetched by \`scripts/vendor/ncsc-tls.sh\` into the git-ignored
\`$cache/\`. **No copy may be committed**: this file is the only part of
the corpus in the tree, and \`scripts/checks/versions.sh\` fails when a copy
reaches it.

- Source: <$url>, linked from
  <https://www.ncsc.nl/documenten/publicaties/2021/januari/19/ict-beveiligingsrichtlijnen-voor-transport-layer-security-2.1>
  as "TLS guidelines 2026-12 NL v1.0" (published 2026-12-09; "gebaseerd op
  de beschikbare informatie tot en met 27 november 2026")
- Edition: "Transport Layer Security (TLS) Beveiligingsrichtlijnen 2026-12
  versie 1.0", the newest on 2026-12-14, superseding the 2025-05 edition
- Fetched: $fetched
- sha256: \`$got\`
- Cached as: \`$cache/$file\`
- Licence: the document states none. <https://www.ncsc.nl/copyright>,
  read on 2026-12-14, says: "Tenzij anders vermeld is op de inhoud van deze
  website de Creative Commons zero-verklaring (CC0) van toepassing." and
  "De CC0 is niet op foto's en logo's van toepassing. Het is dus niet
  toegestaan om een foto of logo te hergebruiken, tenzij bij een foto of
  logo is aangegeven dat dit wel is toegestaan." The PDF carries the NCSC
  logo on its cover, which a verbatim copy cannot leave out, so whether a
  verbatim copy may be redistributed is not clear: cache only, by the rule
  of \`.claude/rules/vendored-inputs.md\`. Cite it by chapter and table.

## Refresh

1. Read the NCSC publication page above for a newer edition.
2. Move the "$item" row of docs/VERSIONS.md to its URL and sha256, and read
   its terms again.
3. Run \`scripts/vendor/ncsc-tls.sh\` and \`scripts/checks/versions.sh\`.
PROV

say "$file cached, sha256 $got"
