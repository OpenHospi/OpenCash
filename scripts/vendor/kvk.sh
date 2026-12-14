#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/kvk.sh
#
# Fetches the sources for the Dutch Business Register (KvK) lookup, all
# cache only (.claude/rules/vendored-inputs.md): none of them grants a
# licence to redistribute its documentation.
#
#   kvk-api           the official KVK API OpenAPI documents (Zoeken,
#                     Basisprofiel, Vestigingsprofiel) from
#                     developers.kvk.nl, with the KVK API Agreement and the
#                     Gebruiksvoorwaarden that govern the data; pinned by
#                     the "KvK API documents" row.
#   openkvk           the overheid.io OpenKvK v3 documentation, its API-key
#                     page, its terms and its prices, as the Internet
#                     Archive captured them (the live pages carry a fresh
#                     CSRF token on every request, so only an archived
#                     capture is byte-stable); pinned by the "OpenKvK v3
#                     documentation captures" row.
#   bedrijfsdata-kvk  the undocumented endpoint OpenCash calls today
#                     (https://free.bedrijfsdata.nl/v1.1/kvk?kvk=<nr>): no
#                     documentation or terms of its own exist, so the cache
#                     holds only the general terms of its operator,
#                     bedrijfsdata.nl; pinned by the "bedrijfsdata.nl
#                     free KvK endpoint" row. The script never calls the
#                     endpoint itself.
#
# Usage:
#   scripts/vendor/kvk.sh          fetch all three into .vendor-cache/ and stamp
#   scripts/vendor/kvk.sh --check  fetch nothing; check the three provenances
#                                  (and the caches, when present)
#
# Requires: curl, shasum.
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

kvk_sha="$(corpus_pin_sha256 "$(corpus_pin_cell "KvK API documents")")"
ovio_sha="$(corpus_pin_sha256 "$(corpus_pin_cell "OpenKvK v3 documentation captures")")"
bd_sha="$(corpus_pin_sha256 "$(corpus_pin_cell "bedrijfsdata.nl free KvK endpoint")")"

kvk_uploads="https://developers.kvk.nl/cms/api/uploads"
wayback="https://web.archive.org/web"

declare_kvk() {
  cache_reset
  cache_entry api_zoeken.yaml "$kvk_uploads/api_zoeken.yaml"
  cache_entry api_basisprofiel.yaml "$kvk_uploads/api_basisprofiel.yaml"
  cache_entry api_vestigingsprofiel.yaml "$kvk_uploads/api_vestigingsprofiel.yaml"
  cache_entry kvk-api-agreement.pdf "$kvk_uploads/kvk-api-agreement.pdf"
  cache_entry Gebruiksvoorwaarden_Verstrekking_en_Gebruik_Handelsregistergegevens.pdf \
    "$kvk_uploads/Gebruiksvoorwaarden_Verstrekking_en_Gebruik_Handelsregistergegevens.pdf"
}

# Each capture by its Wayback timestamp; `id_` asks for the bytes the site
# served, unrewritten. The v3 page was captured zstd-encoded and the archive
# replays it so, which curl here does not decode: it is kept as served.
declare_ovio() {
  cache_reset
  cache_entry documentatie_v3_openkvk.html.zst "$wayback/20261209163658id_/https://overheid.io/documentatie/v3/openkvk"
  cache_entry documentatie.html "$wayback/20260812080716id_/https://overheid.io/documentatie"
  cache_entry algemene-voorwaarden.html "$wayback/20260812081237id_/https://overheid.io/algemene-voorwaarden"
  cache_entry abonnementen.html "$wayback/20260812084614id_/https://overheid.io/abonnementen"
}

declare_bd() {
  cache_reset
  cache_entry algemene-voorwaarden.html "https://www.bedrijfsdata.nl/algemene-voorwaarden/"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    cache_check kvk-api "$kvk_sha"
    cache_check openkvk "$ovio_sha"
    cache_check bedrijfsdata-kvk "$bd_sha"
    corpus_check_done "KvK API, OpenKvK v3 and bedrijfsdata.nl sources, cache only"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/kvk.sh [--check]" ;;
esac

corpus_require curl shasum
fetched="$(corpus_fetched)"

# --- KvK API -------------------------------------------------------------
declare_kvk
cache_fetch kvk-api "$kvk_sha"
for api in zoeken basisprofiel vestigingsprofiel; do
  grep -q 'name: apikey' ".vendor-cache/kvk-api/api_$api.yaml" ||
    die "api_$api.yaml no longer names the apikey header; read the change"
done
grep -q 'rechtsvorm:' .vendor-cache/kvk-api/api_basisprofiel.yaml ||
  die "api_basisprofiel.yaml no longer carries rechtsvorm; read the change"
version_of() { awk '/^  version:/ { gsub(/"/, "", $2); print $2; exit }' ".vendor-cache/kvk-api/api_$1.yaml"; }
v_zoeken="$(version_of zoeken)"
v_basis="$(version_of basisprofiel)"
v_vest="$(version_of vestigingsprofiel)"
files="$(cache_file_list kvk-api)"

mkdir -p docs/specs/kvk-api
cat > docs/specs/kvk-api/PROVENANCE.md << PROV
<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: KVK API (Zoeken, Basisprofiel, Vestigingsprofiel) and its terms

Fetched verbatim by \`scripts/vendor/kvk.sh\` into the git-ignored
\`.vendor-cache/kvk-api/\`. Never commit a copy and never edit it.

- Source: <https://developers.kvk.nl/documentation>, the OpenAPI documents
  its Swagger pages load (\`$kvk_uploads/api_<name>.yaml\`), and the KVK API
  Agreement and Gebruiksvoorwaarden that <https://developers.kvk.nl/terms-of-use>
  links
- Editions: API Zoeken \`info.version\` $v_zoeken, API Basisprofiel
  $v_basis, API Vestigingsprofiel $v_vest (OpenAPI 3.0.2); servers
  \`https://api.kvk.nl/api/v{1,2}\` and the test environment
  \`https://api.kvk.nl/test/api/\`, both under the "Staat der Nederlanden
  Private Root CA – G1" certificate chain; header \`apikey\`
- Pin: the cache tree digest below; the upload URLs are not versioned, so
  the script refuses a fetch whose bytes moved
- Fetched: $fetched
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`.vendor-cache/kvk-api/\`): \`$kvk_sha\`
- Licence: none granted for the documentation. The OpenAPI documents
  declare no \`info.license\`; the developer portal states no licence for
  them. The Gebruiksvoorwaarden govern the register data, not the
  documents; article 4 reads, as read on $fetched: "KVK behoudt zich alle
  aan KVK toekomende rechten van intellectuele eigendom op
  Handelsregistergegevens (zoals het auteursrecht) en op het Handelsregister
  (zoals het databankenrecht) voor." No copy is committed (mode \`cache\`).

## Files

$files

## Refresh

1. Read <https://developers.kvk.nl/documentation> for new API versions and
   <https://developers.kvk.nl/terms-of-use> for new terms.
2. Re-run the script; when it refuses, it prints the per-file sha256s. Move
   the "KvK API documents" row of docs/VERSIONS.md to the digest it reports,
   re-run, and run \`scripts/checks/versions.sh\`.
PROV
say "kvk-api: Zoeken $v_zoeken, Basisprofiel $v_basis, Vestigingsprofiel $v_vest, digest $kvk_sha"

# --- OpenKvK v3 (overheid.io) ----------------------------------------------
declare_ovio
cache_fetch openkvk "$ovio_sha"
grep -q 'ovio-api-key' .vendor-cache/openkvk/documentatie.html ||
  die "the captured documentatie page no longer names the ovio-api-key header"
files="$(cache_file_list openkvk)"

mkdir -p docs/specs/openkvk
cat > docs/specs/openkvk/PROVENANCE.md << PROV
<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: OpenKvK v3 on overheid.io (documentation, API key, terms, prices)

Fetched verbatim by \`scripts/vendor/kvk.sh\` into the git-ignored
\`.vendor-cache/openkvk/\`. Never commit a copy and never edit it.

- Source: <https://overheid.io/documentatie/v3/openkvk>,
  <https://overheid.io/documentatie> (the \`ovio-api-key\` header),
  <https://overheid.io/algemene-voorwaarden> and
  <https://overheid.io/abonnementen>, each as the Internet Archive captured
  it: the live pages embed a new CSRF token in every response, so the
  captures (immutable by their timestamp) are the pin. The v3 page is the
  capture of 2026-12-09; the other three of 2026-08-12, and their visible
  text matched the live pages when the pin was set on 2026-12-14 (prices:
  Small EUR 15/month for 2,500 API calls, Medium EUR 40 for 25,000, Large
  EUR 130 for 100,000).
- API: \`https://api.overheid.io/v3/openkvk\`, \`/v3/openkvk/{id}\`,
  \`/v3/suggest/openkvk/{query}\`; the detail carries \`rechtsvormCode\`
  and \`rechtsvormOmschrijving\`. No OpenAPI document is published.
- Fetched: $fetched
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`.vendor-cache/openkvk/\`): \`$ovio_sha\`
- Licence: none for the documentation. The terms (article 4.1, as read on
  $fetched) license the data only: "De informatie die via de API wordt
  verstrekt mag worden hergebruikt onder de Creative Commons licentie
  Naamsvermelding-Gelijkdelen tenzij in de output anders is aangegeven."
  The pages themselves carry no licence, so no copy is committed (mode
  \`cache\`). \`documentatie_v3_openkvk.html.zst\` is the zstd-encoded
  response as served; read it with \`zstd -dc\`.

## Files

$files

## Refresh

1. Find a newer capture in
   <https://web.archive.org/cdx/search/cdx?url=overheid.io/documentatie/v3/openkvk>
   (or ask the Internet Archive to capture the page) and compare it with
   the live page.
2. Move the timestamps in the script and the "OpenKvK v3 documentation
   captures" row of docs/VERSIONS.md to the digest it reports, re-run, and
   run \`scripts/checks/versions.sh\`.
PROV
say "openkvk: digest $ovio_sha"

# --- free.bedrijfsdata.nl ------------------------------------------------
declare_bd
cache_fetch bedrijfsdata-kvk "$bd_sha"
files="$(cache_file_list bedrijfsdata-kvk)"

mkdir -p docs/specs/bedrijfsdata-kvk
cat > docs/specs/bedrijfsdata-kvk/PROVENANCE.md << PROV
<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: free.bedrijfsdata.nl KvK endpoint (undocumented)

This entry makes a dependency visible that has no specification. OpenCash
calls \`https://free.bedrijfsdata.nl/v1.1/kvk?kvk=<nr>\`, which answers JSON
with \`status\`, \`found\` and \`kvk[]\` of
\`{id, coc, vestiging, name, city, type, active}\`. That shape is known
from use only: no field returns the rechtsvorm.

- Documentation: none found on $fetched. \`https://free.bedrijfsdata.nl/\`
  answers 404, \`/docs\` 404, and \`/v1.1/\` serves an unrelated page of
  search links; bedrijfsdata.nl's developer platform
  (<https://www.bedrijfsdata.nl/bedrijfsdata-nl-developer-platform/>)
  documents its paid, keyed APIs and does not mention the free host.
- Terms: none of its own. The cache holds the operator's general terms,
  which may or may not govern the free host. As read on $fetched they
  limit API output to internal use: "Het gebruiksrecht op datasets en
  API-output is niet-exclusief en niet-overdraagbaar en beperkt tot intern
  gebruik door één organisatie van Klant. Herdistributie, doorverkoop of
  openbaarmaking van (substantiële delen van) datasets of API-output aan
  derden is verboden, tenzij schriftelijk toegestaan." and "Eventuele
  freemium-toegang is onverplicht en niet-afdwingbaar".
- Pin: the cache tree digest below (the terms page only; the script never
  calls the endpoint)
- Fetched: $fetched
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`.vendor-cache/bedrijfsdata-kvk/\`): \`$bd_sha\`
- Licence: none stated for the terms page; no copy is committed.

## Files

$files

## Refresh

1. Look again for documentation or terms of the free host; if any appear,
   add them to the script.
2. Re-run the script; when it refuses, the terms changed: read them, move
   the "bedrijfsdata.nl free KvK endpoint" row of docs/VERSIONS.md to the
   digest it reports, re-run, and run \`scripts/checks/versions.sh\`.
PROV
say "bedrijfsdata-kvk: digest $bd_sha"
