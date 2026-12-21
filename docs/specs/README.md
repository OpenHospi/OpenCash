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
| `congressus-kennisbank` | Congressus help articles `docs/ARCHITECTURE.md` cites (cache only) |
| `entra-docs` | Microsoft identity platform ID token and optional claims references |
| `eur-lex` | EU legal acts (Official Journal, Dutch) |
| `eu-vocabularies` | Publications Office country authority table (the EU member states) |
| `fido-ctap` | FIDO Client to Authenticator Protocol 2.2 (cache only) |
| `ietf-drafts` | IETF Internet-Drafts (OAuth 2.1, OAuth Client ID Metadata Document) |
| `iban-registry` | SWIFT IBAN Registry (supplied by the owner, cache only) |
| `iso-32000` | ISO 32000-1:2008 (PDF 1.7), Adobe's copy (cache only) |
| `kvk-api` | KVK API (Zoeken, Basisprofiel, Vestigingsprofiel) and its terms |
| `laravel-rust-docs` | Laravel for Rust 0.4.0 documentation (crate `laravel-rust`) |
| `mcp` | Model Context Protocol specification 2026-07-28 |
| `mollie-api` | Mollie API OpenAPI document |
| `mollie-docs` | Mollie documentation pages (Connect, webhooks, idempotency, rate limits) |
| `ncsc-tls` | NCSC-NL TLS guidelines (cache only) |
| `nist-pqc` | the NIST cryptography and digital identity standards (post-quantum, AES and GCM, SP 800-63-4) |
| `clamav-docs` | ClamAV 1.5.5 manual pages for clamd, clamdscan and freshclam, and the clamd protocol |
| `openbao-docs` | OpenBao 2.7.3 documentation on seals and post-quantum |
| `openid-connect-backchannel` | OpenID Connect Back-Channel Logout 1.0 |
| `openid-connect-core` | OpenID Connect Core 1.0 |
| `openid-connect-discovery` | OpenID Connect Discovery 1.0 |
| `openid-connect-rpinitiated` | OpenID Connect RP-Initiated Logout 1.0 |
| `owasp-asvs` | OWASP Application Security Verification Standard 5.0.0 |
| `owasp-cheatsheets` | OWASP Cheat Sheet Series (the sheets OpenCash reads) |
| `owasp-top10` | OWASP Top 10:2025 and API Security Top 10 2023 |
| `peppol-bis-billing` | Peppol BIS Billing 3.0 specification, Schematron and code lists (cache only) |
| `peppol-network` | the Dutch Peppol Authority requirements, the Peppol Service Provider Agreement and Internal Regulations, and the peppol.nl and NPa pages on joining (cache only) |
| `peppol-providers` | the API, terms and price pages of the Peppol service providers compared for #1155 (cache only) |
| `payment-formats` | SEPA payment file (pain.001) sources |
| `ponto-connect` | Ponto Connect v2 documentation of the Isabel API Hub and Ponto's terms v5.0 (cache only) |
| `web-standards` | W3C Web Authentication Level 3, XML 1.0 Fifth Edition, the IANA COSE registries |
| `privacy-guidance` | AP DPIA list, WP248 rev.01, EDPB Guidelines 07/2020 (cache only) |
| `processor-terms` | the processing terms of Hetzner, Sentry and Google (cache only) |
| `case-law` | the judgments `docs/ARCHITECTURE.md` cites (cache only) |
| `retention-guidance` | the Belastingdienst brochure on the fiscal bewaarplicht, the Ondernemersplein invoice page and the Nationaal Archief's preferred formats (cache only) |
| `rfc` | the IETF RFCs |
| `rj` | Richtlijnen voor de Jaarverslaggeving (withheld) |
| `sbr-nt` | Nederlandse Taxonomie and Referentie Grootboekschema (cache only) |
| `switching-packages` | the e-Boekhouden.nl page on its auditfile export (cache only) |
| `si-ubl` | SI-UBL 2.0 (NLCIUS) validation Schematron with the CEN/TC 434 rules of EN 16931 |
| `vies` | VIES btw-id validation contract (cache only) |
| `wetten-overheid` | Dutch laws and regulations (basiswettenbestand) |
