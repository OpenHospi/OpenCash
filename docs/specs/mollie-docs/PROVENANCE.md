<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: Mollie documentation pages (Connect, webhooks, idempotency, rate limits, balance and settlements)

Fetched verbatim by `scripts/vendor/mollie-api.sh` into the git-ignored
`.vendor-cache/mollie-docs/`. Never commit a copy and never edit it.

- Source: <https://docs.mollie.com/>, 22 pages in the Markdown form the
  site serves at `<page>.md` (the form its <https://docs.mollie.com/llms.txt>
  index lists); each page carries an `updatedAt` front-matter stamp
- Pin: the cache tree digest below; the pages have no immutable URL, so the
  script refuses a fetch whose bytes moved
- Fetched: 2026-12-18
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file `sha256  path`
  listing of `.vendor-cache/mollie-docs/`): `2445ef364130d2245d4c2ab4cda80b0f320edd34893661a02469a33c2c8f1457`
- Licence: none stated. The pages carry no copyright or licence notice and
  docs.mollie.com links no terms for its documentation; with no licence,
  no copy is committed (mode `cache`).

## Files

- `docs/connect-overview.md` sha256 `64f1e47e7536d8b08bd51e425500ae398476799da484e1783f032d0746be28d2`, from <https://docs.mollie.com/docs/connect-overview.md>
- `docs/authentication-via-oauth.md` sha256 `dcef1b7ba703bb34d22279ecfd935259474744e1dbfc74c9088026221f56d5fc`, from <https://docs.mollie.com/docs/authentication-via-oauth.md>
- `docs/connect-onboard-merchants.md` sha256 `b564c450133f355add87454a7624e2324a1f7bbbb80d7b40ff3ebbaa44c05a32`, from <https://docs.mollie.com/docs/connect-onboard-merchants.md>
- `docs/connect-go-live.md` sha256 `365ffe3946b2b39426f9da8c8d3d0b6438a75ac9fbb26892a1b59b4f8ea894d9`, from <https://docs.mollie.com/docs/connect-go-live.md>
- `docs/permissions.md` sha256 `c3a3bb722fb467a754a1df587cd608a9dd819fdbda074cbf3a1caf079ac9797e`, from <https://docs.mollie.com/docs/permissions.md>
- `docs/balance.md` sha256 `eb1c1d8b62ac2fe1af73d47f9fadd4a8b1abe34e9d9ab8dad64aae17a16d9f59`, from <https://docs.mollie.com/docs/balance.md>
- `docs/payouts.md` sha256 `0054298b198ae44c786ee4278f6213e06f11fa89ff292e11c3d7197b37602b9f`, from <https://docs.mollie.com/docs/payouts.md>
- `docs/settlement-report.md` sha256 `a4a2fe931e750d7f83ce9516094950dc8845cbcb88274ba0b8c21e2600f13cde`, from <https://docs.mollie.com/docs/settlement-report.md>
- `docs/balance-report.md` sha256 `ba3d9ea042bf4b1f6aec57a7e1183f259defbbb00322e91d997ae9de9c6e18dc`, from <https://docs.mollie.com/docs/balance-report.md>
- `docs/payment-links.md` sha256 `3a08dacc18b4779572be72bbd0f74af36b6190ca3388d2089c2767141f0efebe`, from <https://docs.mollie.com/docs/payment-links.md>
- `docs/odoo-mollie-settlements-module.md` sha256 `2da3e8d13a5a5c5bb3c09d523196983e00faf6561b01f9e33072b5286f178e1c`, from <https://docs.mollie.com/docs/odoo-mollie-settlements-module.md>
- `reference/oauth-api.md` sha256 `a44e9e3f1576ccad46034b8472b2e61c32b331fb447bd11ff636fa6f435f5090`, from <https://docs.mollie.com/reference/oauth-api.md>
- `reference/oauth-generate-tokens.md` sha256 `4d8c3eecc0825d1a51491951c3b4eef5fb697f61d6cdc7e3e36e46d0b8c4a98b`, from <https://docs.mollie.com/reference/oauth-generate-tokens.md>
- `reference/oauth-revoke-tokens.md` sha256 `74fe280db1a8ec02a3c2b34fb87009daa65b2e8e303bae09c2e4add7580fea15`, from <https://docs.mollie.com/reference/oauth-revoke-tokens.md>
- `reference/authentication.md` sha256 `1bc210fe29592c288e6f2f1c36fbb1a3f357df6b5a4831da3acc1db36daed6ca`, from <https://docs.mollie.com/reference/authentication.md>
- `reference/api-idempotency.md` sha256 `5a44682c45ac7598c0ce9152f05ef8ab34c9a9201daba143e96c09cb9c591396`, from <https://docs.mollie.com/reference/api-idempotency.md>
- `reference/rate-limiting.md` sha256 `de1b822f3daabfce033b4749c18c3d0aa1b9d38b1ab10c6c59a3bb8c0f737497`, from <https://docs.mollie.com/reference/rate-limiting.md>
- `reference/handling-errors.md` sha256 `629a264391408547f0b583d0afe1b2b958e32d8febfede0fe0f61e21f9097061`, from <https://docs.mollie.com/reference/handling-errors.md>
- `reference/webhooks.md` sha256 `5ffafe46f641e550c867202d2da6d1f59662df5ad5a2e41c8cc3ab155a284819`, from <https://docs.mollie.com/reference/webhooks.md>
- `reference/webhooks-new.md` sha256 `c3b8b7656c4f772713b6770fdf3836c4798323ad0487ef874985d542cc718443`, from <https://docs.mollie.com/reference/webhooks-new.md>
- `reference/webhooks-best-practices.md` sha256 `f2013faaf6d65f3fe16ea2ce7c894b4775bd733b7d1581f2b0e1036e2168486c`, from <https://docs.mollie.com/reference/webhooks-best-practices.md>
- `reference/payments-api-webhooks.md` sha256 `80959813e1f00fc8f5aaf19c3befa44f71bcaaf44c07e7d7dbe686908d893297`, from <https://docs.mollie.com/reference/payments-api-webhooks.md>

## Refresh

1. Re-run the script; when it refuses, it prints the per-file sha256s. Read
   what changed on the pages that moved.
2. Move the "Mollie documentation pages" row of docs/VERSIONS.md to the
   digest it reports, re-run, and run `scripts/checks/versions.sh`.
