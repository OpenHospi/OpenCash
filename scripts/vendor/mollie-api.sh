#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/mollie-api.sh
#
# Fetches the Mollie API inputs OpenCash reads, both cache only
# (.claude/rules/vendored-inputs.md):
#
#   mollie-api   the OpenAPI 3.1 document of mollie/openapi at the commit the
#                "Mollie OpenAPI source" row of docs/VERSIONS.md pins. Its
#                info.license is CC BY-NC-SA 4.0 (NonCommercial); whether a
#                free hosted service counts as NonCommercial is the owner's
#                call, so no copy is committed.
#   mollie-docs  the Markdown form of the docs.mollie.com pages on Mollie
#                Connect (OAuth), webhooks, idempotency, rate limits and
#                errors, pinned by the "Mollie documentation pages" row. The
#                site states no licence.
#
# Each lands in the git-ignored .vendor-cache/<name>/; only
# docs/specs/<name>/PROVENANCE.md is committed.
#
# Usage:
#   scripts/vendor/mollie-api.sh          fetch both into .vendor-cache/ and stamp
#   scripts/vendor/mollie-api.sh --check  fetch nothing; check both provenances
#                                         (and the caches, when present)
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

spec_pin="$(corpus_pin_cell "Mollie OpenAPI source")"
repo="$(corpus_pin_repo "$spec_pin")"
commit="$(corpus_pin_commit "$spec_pin")"
spec_sha="$(corpus_pin_sha256 "$spec_pin")"
docs_pin="$(corpus_pin_cell "Mollie documentation pages")"
docs_sha="$(corpus_pin_sha256 "$docs_pin")"

# The docs.mollie.com pages read, as their `.md` form (the site serves every
# page as Markdown at <page>.md, the form its llms.txt index lists).
pages=(
  docs/connect-overview
  docs/authentication-via-oauth
  docs/connect-onboard-merchants
  docs/connect-go-live
  docs/permissions
  docs/balance
  docs/payouts
  docs/settlement-report
  docs/balance-report
  docs/payment-links
  docs/odoo-mollie-settlements-module
  reference/oauth-api
  reference/oauth-generate-tokens
  reference/oauth-revoke-tokens
  reference/authentication
  reference/api-idempotency
  reference/rate-limiting
  reference/handling-errors
  reference/webhooks
  reference/webhooks-new
  reference/webhooks-best-practices
  reference/payments-api-webhooks
)

declare_spec() {
  cache_reset
  cache_entry README.md "https://raw.githubusercontent.com/$repo/$commit/README.md"
  cache_entry specs.yaml "https://raw.githubusercontent.com/$repo/$commit/specs.yaml"
}

declare_docs() {
  local page
  cache_reset
  for page in "${pages[@]}"; do
    cache_entry "$page.md" "https://docs.mollie.com/$page.md"
  done
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    cache_check mollie-api "$spec_sha"
    corpus_check_pin docs/specs/mollie-api/PROVENANCE.md Pin "commit $commit"
    cache_check mollie-docs "$docs_sha"
    corpus_check_done "Mollie OpenAPI at $commit and the documentation pages, cache only"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/mollie-api.sh [--check]" ;;
esac

corpus_require curl shasum jq
fetched="$(corpus_fetched)"

# The OpenAPI document.
declare_spec
cache_fetch mollie-api "$spec_sha"
spec=".vendor-cache/mollie-api/specs.yaml"
licence="$(awk '/^  license:/ { on = 1; next } on && /identifier:/ { print $2; exit }' "$spec")"
[[ "$licence" = "CC-BY-NC-SA-4.0" ]] ||
  die "specs.yaml now declares licence '$licence'; read it and record the new terms (it may allow a committed copy)"
openapi="$(awk '/^openapi:/ { print $2; exit }' "$spec")"
paths="$(grep -cE '^  /' "$spec" || true)"
committed="$(corpus_commit_date "$repo" "$commit")"
newest="$(corpus_api "https://api.github.com/repos/$repo/commits?per_page=1" | jq -r '.[0].sha // empty')"
[[ "$newest" = "$commit" ]] || say "note: $repo is at $newest, the pin $commit (the repository moves several times a day)"
spec_files="$(cache_file_list mollie-api)"

mkdir -p docs/specs/mollie-api
cat > docs/specs/mollie-api/PROVENANCE.md << PROV
<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: Mollie API OpenAPI document

Fetched verbatim by \`scripts/vendor/mollie-api.sh\` into the git-ignored
\`.vendor-cache/mollie-api/\`. Never commit a copy and never edit it: change
the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/$repo>, the repository Mollie names as the
  OpenAPI specification of its public API (its README: "\`specs.yaml\`:
  OpenAPI 3.1 spec matching Mollie's Public API")
- Pin: commit \`$commit\` ($committed)
- OpenAPI: $openapi, $paths paths, server \`https://api.mollie.com\`
- Fetched: $fetched
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`.vendor-cache/mollie-api/\`): \`$spec_sha\`
- Licence: \`specs.yaml\` declares \`info.license\` "name: Attribution-
  NonCommercial-ShareAlike 4.0 International, identifier:
  CC-BY-NC-SA-4.0". The repository has no LICENSE file and GitHub detects
  none. CC BY-NC-SA 4.0 allows sharing only for NonCommercial purposes.
  Whether OpenCash, a free service run as a hosted application, counts as
  NonCommercial is the owner's call, so this repository keeps no copy
  (mode \`cache\`).

## Files

$spec_files

## Refresh

1. Read <https://github.com/$repo/commits/main> for a newer commit and the
   \`info.license\` it declares.
2. Move the "Mollie OpenAPI source" row of docs/VERSIONS.md to the commit
   and the cache tree digest the script reports.
3. Run \`scripts/vendor/mollie-api.sh\` and \`scripts/checks/versions.sh\`.
PROV
say "mollie-api: $repo at $commit, digest $spec_sha"

# The documentation pages.
declare_docs
cache_fetch mollie-docs "$docs_sha"
docs_files="$(cache_file_list mollie-docs)"
count="${#pages[@]}"

mkdir -p docs/specs/mollie-docs
cat > docs/specs/mollie-docs/PROVENANCE.md << PROV
<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: Mollie documentation pages (Connect, webhooks, idempotency, rate limits, balance and settlements)

Fetched verbatim by \`scripts/vendor/mollie-api.sh\` into the git-ignored
\`.vendor-cache/mollie-docs/\`. Never commit a copy and never edit it.

- Source: <https://docs.mollie.com/>, $count pages in the Markdown form the
  site serves at \`<page>.md\` (the form its <https://docs.mollie.com/llms.txt>
  index lists); each page carries an \`updatedAt\` front-matter stamp
- Pin: the cache tree digest below; the pages have no immutable URL, so the
  script refuses a fetch whose bytes moved
- Fetched: $fetched
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`.vendor-cache/mollie-docs/\`): \`$docs_sha\`
- Licence: none stated. The pages carry no copyright or licence notice and
  docs.mollie.com links no terms for its documentation; with no licence,
  no copy is committed (mode \`cache\`).

## Files

$docs_files

## Refresh

1. Re-run the script; when it refuses, it prints the per-file sha256s. Read
   what changed on the pages that moved.
2. Move the "Mollie documentation pages" row of docs/VERSIONS.md to the
   digest it reports, re-run, and run \`scripts/checks/versions.sh\`.
PROV
say "mollie-docs: $count pages, digest $docs_sha"
