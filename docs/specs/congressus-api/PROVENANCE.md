<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: Congressus API v30 OpenAPI document

Fetched verbatim by `scripts/vendor/congressus-api.sh` into the git-ignored
`.vendor-cache/congressus-api/`. Never commit a copy and never edit it.

- Source: https://api.congressus.nl/v30/openapi.json, the OpenAPI document the API reference
  <https://api.congressus.nl/v30/docs> renders
- Edition: OpenAPI 3.0.2, `info.version` 3.0, 150 paths, API
  version v30 (the document's introduction: "At this moment version v30 is
  the current version")
- Pin: the cache tree digest below; the URL serves the current edition, so
  the script refuses a fetch whose bytes moved
- Fetched: 2026-12-16
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `.vendor-cache/congressus-api/`): `4f038489f8f56f047a05d4608223bec616402993a465bd97c3527f02b7e8974a`
- Licence: none granted. The document declares no `info.license` and
  names `info.termsOfService` <https://www.congressus.nl/voorwaarden>, whose article 12.1 reads, as read
  on 2026-12-14 (the terms page is not cached): "Alle intellectuele eigendomsrechten op de Software, de
  documentatie en ander materiaal van Congressus berusten bij ons" and "Je
  krijgt alleen het gebruiksrecht op de Software zoals uitgewerkt in de
  licentieovereenkomst." No copy is committed (mode `cache`).

## Files

- `openapi.json` sha256 `170ca9cb6bef80822ae0026e61f0a514eec27036465798aef022e90e61ef5e49`, from <https://api.congressus.nl/v30/openapi.json>

## Refresh

1. Re-run the script; when it refuses, the document changed. Read the
   change (diff the cached copy against a fresh download).
2. Move the "Congressus API OpenAPI document" row of docs/VERSIONS.md to the
   digest it reports, re-run, and run `scripts/checks/versions.sh`.
