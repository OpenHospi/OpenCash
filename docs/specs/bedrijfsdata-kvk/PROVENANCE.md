<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: free.bedrijfsdata.nl KvK endpoint (undocumented)

This entry makes a dependency visible that has no specification. OpenCash
calls `https://free.bedrijfsdata.nl/v1.1/kvk?kvk=<nr>`, which answers JSON
with `status`, `found` and `kvk[]` of
`{id, coc, vestiging, name, city, type, active}`. That shape is known
from use only: no field returns the rechtsvorm.

- Documentation: none found on 2026-12-14. `https://free.bedrijfsdata.nl/`
  answers 404, `/docs` 404, and `/v1.1/` serves an unrelated page of
  search links; bedrijfsdata.nl's developer platform
  (<https://www.bedrijfsdata.nl/bedrijfsdata-nl-developer-platform/>)
  documents its paid, keyed APIs and does not mention the free host.
- Terms: none of its own. The cache holds the operator's general terms,
  which may or may not govern the free host. As read on 2026-12-14 they
  limit API output to internal use: "Het gebruiksrecht op datasets en
  API-output is niet-exclusief en niet-overdraagbaar en beperkt tot intern
  gebruik door één organisatie van Klant. Herdistributie, doorverkoop of
  openbaarmaking van (substantiële delen van) datasets of API-output aan
  derden is verboden, tenzij schriftelijk toegestaan." and "Eventuele
  freemium-toegang is onverplicht en niet-afdwingbaar".
- Pin: the cache tree digest below (the terms page only; the script never
  calls the endpoint)
- Fetched: 2026-12-14
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `.vendor-cache/bedrijfsdata-kvk/`): `3fcfc95863edbc072f2e50db82c18556cec0a1ed7492d9b14586c0717af76d8c`
- Licence: none stated for the terms page; no copy is committed.

## Files

- `algemene-voorwaarden.html` sha256 `a3dbc922ef799fb3fdf9fa9a5d53151d98555e740ad84f13742b16ed24313530`, from <https://www.bedrijfsdata.nl/algemene-voorwaarden/>

## Refresh

1. Look again for documentation or terms of the free host; if any appear,
   add them to the script.
2. Re-run the script; when it refuses, the terms changed: read them, move
   the "bedrijfsdata.nl free KvK endpoint" row of docs/VERSIONS.md to the
   digest it reports, re-run, and run `scripts/checks/versions.sh`.
