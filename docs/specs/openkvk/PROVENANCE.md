<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: OpenKvK v3 on overheid.io (documentation, API key, terms, prices)

Fetched verbatim by `scripts/vendor/kvk.sh` into the git-ignored
`.vendor-cache/openkvk/`. Never commit a copy and never edit it.

- Source: <https://overheid.io/documentatie/v3/openkvk>,
  <https://overheid.io/documentatie> (the `ovio-api-key` header),
  <https://overheid.io/algemene-voorwaarden> and
  <https://overheid.io/abonnementen>, each as the Internet Archive captured
  it: the live pages embed a new CSRF token in every response, so the
  captures (immutable by their timestamp) are the pin. The v3 page is the
  capture of 2026-12-09; the other three of 2026-08-12, and their visible
  text matched the live pages when the pin was set on 2026-12-14 (prices:
  Small EUR 15/month for 2,500 API calls, Medium EUR 40 for 25,000, Large
  EUR 130 for 100,000).
- API: `https://api.overheid.io/v3/openkvk`, `/v3/openkvk/{id}`,
  `/v3/suggest/openkvk/{query}`; the detail carries `rechtsvormCode`
  and `rechtsvormOmschrijving`. No OpenAPI document is published.
- Fetched: 2026-12-14
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `.vendor-cache/openkvk/`): `3fa8cd67abb85169fd9bdd01148099d143b53cb8c64af927f304c94838e496ea`
- Licence: none for the documentation. The terms (article 4.1, as read on
  2026-12-14) license the data only: "De informatie die via de API wordt
  verstrekt mag worden hergebruikt onder de Creative Commons licentie
  Naamsvermelding-Gelijkdelen tenzij in de output anders is aangegeven."
  The pages themselves carry no licence, so no copy is committed (mode
  `cache`). `documentatie_v3_openkvk.html.zst` is the zstd-encoded
  response as served; read it with `zstd -dc`.

## Files

- `documentatie_v3_openkvk.html.zst` sha256 `2cae1a313606d2f9a9c04a30fedeaac431ba969980edc0fe1b48d8d835b593e0`, from <https://web.archive.org/web/20261209163658id_/https://overheid.io/documentatie/v3/openkvk>
- `documentatie.html` sha256 `60cb0bbcf477b1d296159f164793998f968c022616e735a8e05d1fcc2f5b0ebc`, from <https://web.archive.org/web/20260812080716id_/https://overheid.io/documentatie>
- `algemene-voorwaarden.html` sha256 `1b0439cdc79e7235271353b3f87a7974a2e0eeb31d1ca2217db86912738fd606`, from <https://web.archive.org/web/20260812081237id_/https://overheid.io/algemene-voorwaarden>
- `abonnementen.html` sha256 `5086ef2b0f838ee51af964ce9f5f02b74e4f692e46570a7d99e0f0b5e1ec9504`, from <https://web.archive.org/web/20260812084614id_/https://overheid.io/abonnementen>

## Refresh

1. Find a newer capture in
   <https://web.archive.org/cdx/search/cdx?url=overheid.io/documentatie/v3/openkvk>
   (or ask the Internet Archive to capture the page) and compare it with
   the live page.
2. Move the timestamps in the script and the "OpenKvK v3 documentation
   captures" row of docs/VERSIONS.md to the digest it reports, re-run, and
   run `scripts/checks/versions.sh`.
