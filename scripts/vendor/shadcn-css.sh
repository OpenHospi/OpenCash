#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/shadcn-css.sh
#
# Vendors `dist/tailwind.css` of the `shadcn` npm package (the keyframes,
# variants and utilities its components use), the one file of the package
# resources/css/app.css imports, so the package and its CLI dependencies stay
# out of package-lock.json. The "shadcn Tailwind CSS" row of docs/VERSIONS.md
# pins the tarball by its npm integrity and the file by its sha256. MIT, so
# the file is committed verbatim beside the package's LICENSE.md.
#
# Usage:
#   scripts/vendor/shadcn-css.sh          fetch the tarball and write the file
#   scripts/vendor/shadcn-css.sh --check  fetch nothing; check the file and
#                                         its PROVENANCE.md against the row
#
# Requires: curl, tar, shasum, openssl (the fetch); shasum and awk (the check).
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="resources/css/vendor/shadcn"
item="shadcn Tailwind CSS"

pin="$(corpus_pin_cell "$item")"
url="$(awk '{ print $1; exit }' <<< "$pin")"
integrity="$(corpus_pin_field integrity "$pin")"
want="$(corpus_pin_sha256 "$pin")"
[[ "$url" =~ ^https://registry\.npmjs\.org/shadcn/-/shadcn-[0-9]+\.[0-9]+\.[0-9]+\.tgz$ ]] ||
  die "the $item row names no shadcn tarball on registry.npmjs.org: '$url'"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    corpus_check_pin "$dest/PROVENANCE.md" Source "$url"
    corpus_check_pin "$dest/PROVENANCE.md" sha256 "$want"
    got="$(corpus_sha256 "$dest/tailwind.css")"
    [[ "$got" = "$want" ]] || corpus_fail "$dest/tailwind.css hashes to $got, $corpus_matrix pins $want"
    corpus_check_done "$dest at $want"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/shadcn-css.sh [--check]" ;;
esac

corpus_require curl tar shasum openssl

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

say "$url"
corpus_download "$url" "$tmp/shadcn.tgz" || die "download of $url failed"
got="sha512-$(openssl dgst -sha512 -binary "$tmp/shadcn.tgz" | openssl base64 -A)"
[[ "$got" = "$integrity" ]] || die "the tarball has integrity $got, the pin records $integrity"
tar -xzf "$tmp/shadcn.tgz" -C "$tmp" package/dist/tailwind.css package/LICENSE.md
got="$(corpus_sha256 "$tmp/package/dist/tailwind.css")"
[[ "$got" = "$want" ]] || die "dist/tailwind.css hashes to $got, the pin records $want"

rm -rf "$dest"
mkdir -p "$dest"
cp "$tmp/package/dist/tailwind.css" "$tmp/package/LICENSE.md" "$dest/"
fetched="$(corpus_fetched)"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes third-party material; it keeps its upstream licence. -->

# Provenance: shadcn Tailwind CSS

Fetched verbatim by \`scripts/vendor/shadcn-css.sh\`. Never edit it; move the
pin and re-run the script.

- Source: $url, \`package/dist/tailwind.css\` and \`package/LICENSE.md\`
- Integrity: \`$integrity\`
- Fetched: $fetched
- sha256: \`$want\` (\`tailwind.css\`)
- Licence: MIT, Copyright (c) 2023 shadcn (\`LICENSE.md\`)

## Refresh

1. Read the change between the pinned and the new \`dist/tailwind.css\`.
2. Move the "$item" row of docs/VERSIONS.md to the new tarball, its
   integrity (\`npm view shadcn@<version> dist.integrity\`) and the file's
   sha256, then run this script and \`scripts/checks/versions.sh\`.
PROV

say "$dest/tailwind.css, sha256 $want"
