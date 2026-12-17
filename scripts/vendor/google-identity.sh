#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# scripts/vendor/google-identity.sh
#
# Fetches the sources of the admin dashboard's sign-in through Google
# Workspace (docs/ARCHITECTURE.md 4.4), cache only
# (.claude/rules/vendored-inputs.md): neither document states a licence.
#
#   google-identity   Google's OpenID Connect discovery document and the
#                     discovery document of the Cloud Identity API v1, whose
#                     groups.memberships methods read an admin's groups;
#                     pinned by the "Google Identity documents" row.
#
# Usage:
#   scripts/vendor/google-identity.sh          fetch into .vendor-cache/ and stamp
#   scripts/vendor/google-identity.sh --check  fetch nothing; check the provenance
#                                              (and the cache, when present)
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

pin="$(corpus_pin_sha256 "$(corpus_pin_cell "Google Identity documents")")"
artifacts=4a62d90c3bc4602b07bed10a72e4b5431b76ce78

declare_google() {
  cache_reset
  cache_entry openid-configuration.json "https://accounts.google.com/.well-known/openid-configuration"
  # The live discovery document reorders its keys on every request, so the pin is
  # googleapis/discovery-artifact-manager, which commits each revision.
  cache_entry cloudidentity-v1.json \
    "https://raw.githubusercontent.com/googleapis/discovery-artifact-manager/$artifacts/discoveries/cloudidentity.v1.json"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    cache_check google-identity "$pin"
    corpus_check_done "Google Identity documents, cache only"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/google-identity.sh [--check]" ;;
esac

corpus_require curl shasum jq
fetched="$(corpus_fetched)"

declare_google
cache_fetch google-identity "$pin"
oidc=".vendor-cache/google-identity/openid-configuration.json"
api=".vendor-cache/google-identity/cloudidentity-v1.json"
[[ "$(jq -r '.id_token_signing_alg_values_supported | join(",")' "$oidc")" = "RS256" ]] ||
  die "Google's ID tokens are no longer RS256 only; read the change"
[[ "$(jq -r '.authorization_response_iss_parameter_supported' "$oidc")" = "true" ]] ||
  die "Google no longer sends iss in the authorization response; read the change"
jq -e '.resources.groups.resources.memberships.methods.searchDirectGroups' "$api" >/dev/null ||
  die "the Cloud Identity API no longer has searchDirectGroups; read the change"
revision="$(jq -r '.revision' "$api")"
files="$(cache_file_list google-identity)"

mkdir -p docs/specs/google-identity
cat > docs/specs/google-identity/PROVENANCE.md << PROV
<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: Google OpenID Connect discovery and the Cloud Identity API v1

Fetched verbatim by \`scripts/vendor/google-identity.sh\` into the git-ignored
\`.vendor-cache/google-identity/\`. Never commit a copy and never edit it.

- Source: Google's OpenID Connect discovery document
  (<https://accounts.google.com/.well-known/openid-configuration>: the
  endpoints, \`jwks_uri\`, RS256 only, and
  \`authorization_response_iss_parameter_supported\`), and the API
  discovery document of the Cloud Identity API v1, revision $revision, as
  \`googleapis/discovery-artifact-manager\` commit \`$artifacts\` holds it
  (the live document reorders its keys on every request),
  whose \`groups.memberships.searchDirectGroups\` works on every Workspace
  edition and whose \`searchTransitiveGroups\` needs Enterprise or Cloud
  Identity Premium
- Pin: the cache tree digest below; neither URL is versioned, so the script
  refuses a fetch whose bytes moved
- Fetched: $fetched
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`.vendor-cache/google-identity/\`): \`$pin\`
- Licence: none stated in either document; no copy is committed.

## Files

$files

## Refresh

1. Re-run the script; when it refuses, the documents changed. Read the
   change against \`src/google_workspace.rs\` and docs/ARCHITECTURE.md 4.4.
2. Move the "Google Identity documents" row of docs/VERSIONS.md to the
   digest it reports, re-run, and run \`scripts/checks/versions.sh\`.
PROV
say "google-identity: Cloud Identity revision $revision, digest $pin"
