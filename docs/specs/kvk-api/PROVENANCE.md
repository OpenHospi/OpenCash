<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: KVK API (Zoeken, Basisprofiel, Vestigingsprofiel) and its terms

Fetched verbatim by `scripts/vendor/kvk.sh` into the git-ignored
`.vendor-cache/kvk-api/`. Never commit a copy and never edit it.

- Source: <https://developers.kvk.nl/documentation>, the OpenAPI documents
  its Swagger pages load (`https://developers.kvk.nl/cms/api/uploads/api_<name>.yaml`), and the KVK API
  Agreement and Gebruiksvoorwaarden that <https://developers.kvk.nl/terms-of-use>
  links
- Editions: API Zoeken `info.version` 2.1.0, API Basisprofiel
  1.5.0, API Vestigingsprofiel 1.4.0 (OpenAPI 3.0.2); servers
  `https://api.kvk.nl/api/v{1,2}` and the test environment
  `https://api.kvk.nl/test/api/`, both under the "Staat der Nederlanden
  Private Root CA – G1" certificate chain; header `apikey`
- Pin: the cache tree digest below; the upload URLs are not versioned, so
  the script refuses a fetch whose bytes moved
- Fetched: 2026-12-14
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `.vendor-cache/kvk-api/`): `a3291d61951a8a976be137b18e4b63eb1445b7371f6de19d1c0980d53d587855`
- Licence: none granted for the documentation. The OpenAPI documents
  declare no `info.license`; the developer portal states no licence for
  them. The Gebruiksvoorwaarden govern the register data, not the
  documents; article 4 reads, as read on 2026-12-14: "KVK behoudt zich alle
  aan KVK toekomende rechten van intellectuele eigendom op
  Handelsregistergegevens (zoals het auteursrecht) en op het Handelsregister
  (zoals het databankenrecht) voor." No copy is committed (mode `cache`).

## Files

- `api_zoeken.yaml` sha256 `de37f3cb1f5bc0d3e9f91eb70447ff0d98a859f7a7bd053932a53c3afc256da6`, from <https://developers.kvk.nl/cms/api/uploads/api_zoeken.yaml>
- `api_basisprofiel.yaml` sha256 `87f8159c87e51105f4fc59b512e26f6660d4335020465020388fc225d78d770e`, from <https://developers.kvk.nl/cms/api/uploads/api_basisprofiel.yaml>
- `api_vestigingsprofiel.yaml` sha256 `9439e3383141d1b1a259b0f3bca8ad65ae34b5c13d31ccf854b19430322c5e1c`, from <https://developers.kvk.nl/cms/api/uploads/api_vestigingsprofiel.yaml>
- `kvk-api-agreement.pdf` sha256 `bc106fec8ac3ff8c9e451535d6fa9c65f74f068ff02797ba893eb2ec5068f03c`, from <https://developers.kvk.nl/cms/api/uploads/kvk-api-agreement.pdf>
- `Gebruiksvoorwaarden_Verstrekking_en_Gebruik_Handelsregistergegevens.pdf` sha256 `47e1fd9bb89f733663528182a1b5c787001e5726dbeef79438d128bf5a123999`, from <https://developers.kvk.nl/cms/api/uploads/Gebruiksvoorwaarden_Verstrekking_en_Gebruik_Handelsregistergegevens.pdf>

## Refresh

1. Read <https://developers.kvk.nl/documentation> for new API versions and
   <https://developers.kvk.nl/terms-of-use> for new terms.
2. Re-run the script; when it refuses, it prints the per-file sha256s. Move
   the "KvK API documents" row of docs/VERSIONS.md to the digest it reports,
   re-run, and run `scripts/checks/versions.sh`.
