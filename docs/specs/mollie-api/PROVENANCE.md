<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: Mollie API OpenAPI document

Fetched verbatim by `scripts/vendor/mollie-api.sh` into the git-ignored
`.vendor-cache/mollie-api/`. Never commit a copy and never edit it: change
the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/mollie/openapi>, the repository Mollie names as the
  OpenAPI specification of its public API (its README: "`specs.yaml`:
  OpenAPI 3.1 spec matching Mollie's Public API")
- Pin: commit `2e36b66aa7cfc1528e4c94ef5ceb98aa381f416b` (2026-12-14T14:13:38Z)
- OpenAPI: 3.1.0, 104 paths, server `https://api.mollie.com`
- Fetched: 2026-12-16
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `.vendor-cache/mollie-api/`): `7fd4044832b23be203290232dcea1afd29d214d019325dd3b6363946ee7a39be`
- Licence: `specs.yaml` declares `info.license` "name: Attribution-
  NonCommercial-ShareAlike 4.0 International, identifier:
  CC-BY-NC-SA-4.0". The repository has no LICENSE file and GitHub detects
  none. CC BY-NC-SA 4.0 allows sharing only for NonCommercial purposes.
  Whether OpenCash, a free service run as a hosted application, counts as
  NonCommercial is the owner's call, so this repository keeps no copy
  (mode `cache`).

## Files

- `README.md` sha256 `0e8501280ca8d048ca9553b8525e9122845d699c8158f2e4022bbcae2ab750d5`, from <https://raw.githubusercontent.com/mollie/openapi/2e36b66aa7cfc1528e4c94ef5ceb98aa381f416b/README.md>
- `specs.yaml` sha256 `ac8fec10e9b200ddec467875e9e0f90831f0a88d2a9d4aed5e49876fef233ccf`, from <https://raw.githubusercontent.com/mollie/openapi/2e36b66aa7cfc1528e4c94ef5ceb98aa381f416b/specs.yaml>

## Refresh

1. Read <https://github.com/mollie/openapi/commits/main> for a newer commit and the
   `info.license` it declares.
2. Move the "Mollie OpenAPI source" row of docs/VERSIONS.md to the commit
   and the cache tree digest the script reports.
3. Run `scripts/vendor/mollie-api.sh` and `scripts/checks/versions.sh`.
