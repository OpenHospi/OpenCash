<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Vendored sources

Each folder holds one source OpenCash implements, fetched verbatim by its
script under `scripts/vendor/` at the pin in `docs/VERSIONS.md`. The
folder's `PROVENANCE.md` names the source, the version, the date fetched,
the licence and how to refresh it. A source whose licence forbids
redistribution keeps only its `PROVENANCE.md` here; the file itself is in
the git-ignored `.vendor-cache/`. This README is the only hand-written file
under `docs/specs/` (`.claude/rules/vendored-inputs.md`).

| Folder | Source |
|---|---|
| `bank-formats` | bank statement format sources |
| `bedrijfsdata-kvk` | free.bedrijfsdata.nl KvK endpoint (undocumented) |
| `belastingdienst` | Belastingdienst guidance and ODB specifications |
| `berlin-group-nextgenpsd2` | Berlin Group NextGenPSD2 XS2A Framework OpenAPI 1.3.16 |
| `congressus-api` | Congressus API v30 OpenAPI document |
| `eur-lex` | EU legal acts (Official Journal, Dutch) |
| `kvk-api` | KVK API (Zoeken, Basisprofiel, Vestigingsprofiel) and its terms |
| `laravel-rust-docs` | Laravel for Rust 0.3.0 documentation (crate `laravel-rust`) |
| `mollie-api` | Mollie API OpenAPI document |
| `mollie-docs` | Mollie documentation pages (Connect, webhooks, idempotency, rate limits) |
| `ncsc-tls` | NCSC-NL TLS guidelines (cache only) |
| `nist-pqc` | the NIST cryptography and digital identity standards (post-quantum, AES and GCM, SP 800-63-4) |
| `openid-connect-backchannel` | OpenID Connect Back-Channel Logout 1.0 |
| `openid-connect-core` | OpenID Connect Core 1.0 |
| `openid-connect-discovery` | OpenID Connect Discovery 1.0 |
| `openid-connect-rpinitiated` | OpenID Connect RP-Initiated Logout 1.0 |
| `openkvk` | OpenKvK v3 on overheid.io (documentation, API key, terms, prices) |
| `owasp-asvs` | OWASP Application Security Verification Standard 5.0.0 |
| `owasp-cheatsheets` | OWASP Cheat Sheet Series (the sheets OpenCash reads) |
| `owasp-top10` | OWASP Top 10:2025 and API Security Top 10 2023 |
| `web-standards` | W3C Web Authentication Level 3, XML 1.0 Fifth Edition, the IANA COSE registries |
| `rfc` | the IETF RFCs |
| `rj` | Richtlijnen voor de Jaarverslaggeving (withheld) |
| `sbr-nt` | Nederlandse Taxonomie and Referentie Grootboekschema (cache only) |
| `vies` | VIES btw-id validation contract (cache only) |
| `wetten-overheid` | Dutch laws and regulations (basiswettenbestand) |
