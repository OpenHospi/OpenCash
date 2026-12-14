#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/congressus-api.sh
#
# Fetches the Congressus API v30 OpenAPI document, cache only
# (.claude/rules/vendored-inputs.md): Congressus's terms reserve every
# intellectual property right in its documentation and grant no licence to
# redistribute it, so the bytes land in the git-ignored
# .vendor-cache/congressus-api/ and only docs/specs/congressus-api/
# PROVENANCE.md is committed. The "Congressus API OpenAPI document" row of
# docs/VERSIONS.md pins the sha256 of the cache tree; the URL is not
# versioned per edition, so the script refuses a fetch whose bytes moved.
#
# Usage:
#   scripts/vendor/congressus-api.sh          fetch into .vendor-cache/ and stamp
#   scripts/vendor/congressus-api.sh --check  fetch nothing; check the provenance
#                                             (and the cache, when present)
#
# Requires: curl, shasum, jq.
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"
# shellcheck source=scripts/vendor/lib/cache-only.sh
# shellcheck disable=SC1091
. "$root/scripts/vendor/lib/cache-only.sh"

name="congressus-api"
pin="$(corpus_pin_cell "Congressus API OpenAPI document")"
url="$(awk '{ print $1; exit }' <<< "$pin")"
sha="$(corpus_pin_sha256 "$pin")"
[[ "$url" = https://api.congressus.nl/v30/openapi.json ]] || die "the pin names '$url', not the v30 OpenAPI document"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    cache_check "$name" "$sha"
    corpus_check_pin "docs/specs/$name/PROVENANCE.md" Source "$url"
    corpus_check_done "Congressus API v30 OpenAPI, cache only"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/congressus-api.sh [--check]" ;;
esac

corpus_require curl shasum jq
fetched="$(corpus_fetched)"

cache_entry openapi.json "$url"
cache_fetch "$name" "$sha"
doc=".vendor-cache/$name/openapi.json"
openapi="$(jq -r '.openapi' "$doc")"
version="$(jq -r '.info.version' "$doc")"
licence="$(jq -r '.info.license.name // "none"' "$doc")"
terms="$(jq -r '.info.termsOfService // empty' "$doc")"
paths="$(jq -r '.paths | length' "$doc")"
[[ "$licence" = "none" ]] || die "the document now declares licence '$licence'; read it and record the new terms"
[[ "$terms" = "https://www.congressus.nl/voorwaarden" ]] ||
  die "the document now names terms '$terms'; read them and record the new terms"
files="$(cache_file_list "$name")"

mkdir -p "docs/specs/$name"
cat > "docs/specs/$name/PROVENANCE.md" << PROV
<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: Congressus API v30 OpenAPI document

Fetched verbatim by \`scripts/vendor/congressus-api.sh\` into the git-ignored
\`.vendor-cache/$name/\`. Never commit a copy and never edit it.

- Source: $url, the OpenAPI document the API reference
  <https://api.congressus.nl/v30/docs> renders
- Edition: OpenAPI $openapi, \`info.version\` $version, $paths paths, API
  version v30 (the document's introduction: "At this moment version v30 is
  the current version")
- Pin: the cache tree digest below; the URL serves the current edition, so
  the script refuses a fetch whose bytes moved
- Fetched: $fetched
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`.vendor-cache/$name/\`): \`$sha\`
- Licence: none granted. The document declares no \`info.license\` and
  names \`info.termsOfService\` <$terms>, whose article 12.1 reads, as read
  on 2026-12-14 (the terms page is not cached): "Alle intellectuele eigendomsrechten op de Software, de
  documentatie en ander materiaal van Congressus berusten bij ons" and "Je
  krijgt alleen het gebruiksrecht op de Software zoals uitgewerkt in de
  licentieovereenkomst." No copy is committed (mode \`cache\`).

## Files

$files

## Refresh

1. Re-run the script; when it refuses, the document changed. Read the
   change (diff the cached copy against a fresh download).
2. Move the "Congressus API OpenAPI document" row of docs/VERSIONS.md to the
   digest it reports, re-run, and run \`scripts/checks/versions.sh\`.
PROV
say "$name: OpenAPI $openapi, $paths paths, digest $sha"
