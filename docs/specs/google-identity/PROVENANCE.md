<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: Google OpenID Connect discovery and the Cloud Identity API v1

Fetched verbatim by `scripts/vendor/google-identity.sh` into the git-ignored
`.vendor-cache/google-identity/`. Never commit a copy and never edit it.

- Source: Google's OpenID Connect discovery document
  (<https://accounts.google.com/.well-known/openid-configuration>: the
  endpoints, `jwks_uri`, RS256 only, and
  `authorization_response_iss_parameter_supported`), and the API
  discovery document of the Cloud Identity API v1, revision 20261116, as
  `googleapis/discovery-artifact-manager` commit `4a62d90c3bc4602b07bed10a72e4b5431b76ce78` holds it
  (the live document reorders its keys on every request),
  whose `groups.memberships.searchDirectGroups` works on every Workspace
  edition and whose `searchTransitiveGroups` needs Enterprise or Cloud
  Identity Premium
- Pin: the cache tree digest below; neither URL is versioned, so the script
  refuses a fetch whose bytes moved
- Fetched: 2026-12-17
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `.vendor-cache/google-identity/`): `c6d9bc17aedf4abc246675af723e5f70815c7e312a2809b356d03a67ed69ed8f`
- Licence: none stated in either document; no copy is committed.

## Files

- `openid-configuration.json` sha256 `f86b185fd428f81d7efaa83ec256693b3abedb57ddfcc6a826f5f396b4827f02`, from <https://accounts.google.com/.well-known/openid-configuration>
- `cloudidentity-v1.json` sha256 `3670de4645d8974766d5259cbc55cf9a7b5bc17c0184b3eddebd98958f97547b`, from <https://raw.githubusercontent.com/googleapis/discovery-artifact-manager/4a62d90c3bc4602b07bed10a72e4b5431b76ce78/discoveries/cloudidentity.v1.json>

## Refresh

1. Re-run the script; when it refuses, the documents changed. Read the
   change against `src/google_workspace.rs` and docs/ARCHITECTURE.md 4.4.
2. Move the "Google Identity documents" row of docs/VERSIONS.md to the
   digest it reports, re-run, and run `scripts/checks/versions.sh`.
