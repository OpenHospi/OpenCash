<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Pinned version matrix

This file is the single source of truth for every version pin of OpenCash.
When it and a file that repeats a pin disagree, that is drift: fix the
disagreement, never let either side win by default.
`scripts/checks/versions.sh` reads every vendored `PROVENANCE.md` and every
vendored file back against the rows below.

No specification governs this file: our own design.

## Toolchain and framework

| Item | Pin | Repeated in |
|---|---|---|
| Rust toolchain | 1.100.1 | `rust-toolchain.toml` |
| Rust MSRV | 1.99 (the `rust-version` the Laravel for Rust scaffold sets) | `Cargo.toml` |
| Laravel CLI | 0.5.5 (the scaffold was generated with it on 2026-12-14) | — |
| laravel-rust crate | 0.4 (beta; breaking changes before 1.0) | `Cargo.toml`, `Cargo.lock` |
| Laravel for Rust agent skills | the eight skills of the starter kit `laravel/rust` at tag `v0.4.0`, commit `7ea488936809e5f708c9a137fec987337a674cbc` (`.agents/skills/`, copied verbatim; MIT) | `.agents/skills/` |
| Node.js | 26.15.0 | `.node-version` (`package.json` `engines` keeps the scaffold's range) |
| OpenBao (tests and CI) | 2.7.3 (2026-11-19, the newest release on 2026-12-15), `openbao_2.7.3_linux_amd64.tar.gz` sha256 `131df9a21cf3dd2dff47107110b369c9974cbdaa482bcbc723b81b3403c68ecd` | `.github/actions/openbao/action.yml` |

## Specifications

<!-- Each section below is owned by one vendoring script family. Rows name the
     edition read and pinned, and the PROVENANCE.md that repeats it. -->

### Security, identity and cryptography

| Item | Pin | Repeated in |
|---|---|---|
| IETF RFCs | the RFCs of the `RFC NNNN` rows of the corpora table below, the text form of each as the RFC Editor publishes it (IETF Trust Legal Provisions; RFC 8446 is obsoleted by RFC 9846, which is pinned in its place) | `docs/specs/rfc/PROVENANCE.md` |
| Hybrid ECDHE-MLKEM key agreement for TLS 1.3 | RFC 10024 (August 2026, Proposed Standard), the RFC `draft-ietf-tls-ecdhe-mlkem-05` became; defines `X25519MLKEM768` (codepoint 0x11EC), with RFC 9954 (Hybrid Key Exchange in TLS 1.3, from `draft-ietf-tls-hybrid-design`) and RFC 9846 (TLS 1.3) | `docs/specs/rfc/PROVENANCE.md` |
| OpenID Connect Core 1.0 | incorporating errata set 2 (2023-12-15), Final | `docs/specs/openid-connect-core/PROVENANCE.md` |
| OpenID Connect Discovery 1.0 | incorporating errata set 2 (2023-12-15), Final | `docs/specs/openid-connect-discovery/PROVENANCE.md` |
| OpenID Connect RP-Initiated Logout 1.0 | Final (2022-09-12) | `docs/specs/openid-connect-rpinitiated/PROVENANCE.md` |
| OpenID Connect Back-Channel Logout 1.0 | incorporating errata set 1 (2023-12-15), Final | `docs/specs/openid-connect-backchannel/PROVENANCE.md` |
| OWASP ASVS | 5.0.0 (May 2025, the newest release on 2026-12-14; the `latest` release on GitHub is a moving bleeding-edge build and is not pinned; cited by requirement id with the edition, `scripts/checks/asvs-citations.sh` checks each id against the vendored text) | `docs/specs/owasp-asvs/PROVENANCE.md` |
| OWASP Cheat Sheet Series | the 30 sheets on authentication and multi-factor authentication, authorisation and multi-tenancy, sessions, cryptography, TLS and post-quantum, secrets and logging that `scripts/vendor/owasp-cheatsheets.sh` lists, at the `master` commit of 2026-12-14 (the series has no releases) | `docs/specs/owasp-cheatsheets/PROVENANCE.md` |
| OWASP Top 10 and API Security Top 10 | the Top 10:2025 and the API Security Top 10 2023, English text (the series publish no release tags; cited by category id, A01 and API1) | `docs/specs/owasp-top10/PROVENANCE.md` |
| NIST FIPS 203 (ML-KEM) | Module-Lattice-Based Key-Encapsulation Mechanism Standard, published 2024-08-13 (the only edition on 2026-12-14; errata listed for a future update) | `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST FIPS 204 (ML-DSA) | Module-Lattice-Based Digital Signature Standard, published 2024-08-13 (the only edition on 2026-12-14; errata listed for a future update) | `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST FIPS 205 (SLH-DSA) | Stateless Hash-Based Digital Signature Standard, published 2024-08-13 | `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST SP 800-227 | Recommendations for Key-Encapsulation Mechanisms, final, September 2025 | `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST IR 8547 | Transition to Post-Quantum Cryptography Standards, final, October 2026 | `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST FIPS 197 and SP 800-38D | AES (FIPS 197 update 1, May 2023) and GCM (SP 800-38D, November 2007), the encryption at rest | `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST SP 800-63B-4 and 800-63C-4 | Digital Identity Guidelines, authenticators and federation, July 2025 | `docs/specs/nist-pqc/PROVENANCE.md` |
| W3C and IANA | Web Authentication Level 3 (Recommendation, 2026-08-25), XML 1.0 Fifth Edition (2008-11-26) and the IANA COSE registries, with the W3C licences they link | `docs/specs/web-standards/PROVENANCE.md` |
| NCSC-NL TLS guidelines | Transport Layer Security (TLS) Beveiligingsrichtlijnen 2026-12 versie 1.0 (published 2026-12-09), cache only: the site's CC0 grant excepts logos and the PDF carries the NCSC logo | `docs/specs/ncsc-tls/PROVENANCE.md` |

### Dutch fiscal and legal sources

| Item | Pin | Repeated in |
|---|---|---|
| Dutch fiscal and corporate law (BWB) | the 31 `BWB ...` toestanden of the corpora table below: Wet OB 1968 with its Uitvoeringsbesluit and Uitvoeringsbeschikking, Wet Vpb 1969, AWR and Uitvoeringsregeling AWR 1994, Wet LB 1964 (one row per tax year 2024 to 2026 and the text in force now), Uitvoeringsbesluit LB 1965 and Uitvoeringsregeling LB 2011, Uitvoeringsbesluit IB 2001, BW Boek 2, 3 and 6, Besluit modellen jaarrekening, Handelsregisterwet 2007 and Handelsregisterbesluit 2008, Wft (PSD2 AIS question only), UAVG, Telecommunicatiewet, Wwft and Uitvoeringsbesluit Wwft 2018, Alcoholwet and Alcoholbesluit, Sv, Sr and the Auteurswet; each pinned at the toestand its row names; cited by article | `docs/specs/wetten-overheid/PROVENANCE.md` |
| EU law (Official Journal) | AVG/GDPR (EU) 2016/679 with its corrigenda of 2018 and 2021, PSD2 (EU) 2015/2366, PSD2 RTS (EU) 2018/389, VAT cooperation regulation (EU) 904/2010 (VIES, art. 31), the btw directive 2006/112/EG, e-Evidence (EU) 2023/1543 with its corrigendum and Directive (EU) 2023/1544, the processor clauses (EU) 2021/915 with its corrigendum; each as first published in Dutch (no consolidation); reuse under Decision 2011/833/EU | `docs/specs/eur-lex/PROVENANCE.md` |
| Belastingdienst guidance and ODB specifications | 34 guidance pages as served on 2026-12-16 (guidance, not law) and the ODB packages OB aangifte 2026 (NT20) v09, OB aangifte 2027 (NT21) v03 and VPB aangifte 2026 (NT21) v06, of which only the rubriek and rule definitions are committed (OpenCash reports and never files) | `docs/specs/belastingdienst/PROVENANCE.md` |
| Nederlandse Taxonomie and RGS | NT21 (package NT21_20261217, SBR) for the report structure of the OB and VPB aangifte and the KVK jaarverantwoording of organisaties-zonder-winststreven; RGS 3.9 final (2026-12-11), whose workbook maps no account onto the NT and whose RGS Taxonomie has no mapping to the KVK entry point for organisaties-zonder-winststreven, so the mapping from accounts to it is OpenCash's own work; cache only | `docs/specs/sbr-nt/PROVENANCE.md` |
| btw-id validation (VIES) | SOAP `checkVatService` and the REST OpenAPI "Vies on-the-Web Endpoint" 1.0.0 as served on 2026-12-14; cache only | `docs/specs/vies/PROVENANCE.md` |
| Richtlijnen RJ 640 and RJk C1 (organisaties-zonder-winststreven) | editie 2026 applies to boekjaren from 2026-01-01; withheld, no edition licensed yet (Wolters Kluwer, paid) | `docs/specs/rj/PROVENANCE.md` |

### Integrations

| Item | Pin | Repeated in |
|---|---|---|
| Mollie API | API v2 as `mollie/openapi` commit `2e36b66aa7cfc1528e4c94ef5ceb98aa381f416b` describes it (OpenAPI 3.1; Mollie Connect OAuth at `https://my.mollie.com/oauth2/authorize` and `https://api.mollie.com/oauth2/tokens`); cache only | `docs/specs/mollie-api/PROVENANCE.md`, `docs/specs/mollie-docs/PROVENANCE.md` |
| Congressus API | v30 (`https://api.congressus.nl/v30`, OpenAPI `info.version` 3.0; bearer API key per administration); cache only | `docs/specs/congressus-api/PROVENANCE.md` |
| KvK API | Zoeken 2.1.0 (`/api/v2/zoeken`), Basisprofiel 1.5.0 and Vestigingsprofiel 1.4.0 (`/api/v1`), header `apikey`; cache only | `docs/specs/kvk-api/PROVENANCE.md` |
| OpenKvK (overheid.io) | v3 (`https://api.overheid.io/v3/openkvk`, header `ovio-api-key`); no OpenAPI document published; cache only | `docs/specs/openkvk/PROVENANCE.md` |
| bedrijfsdata.nl KvK lookup | `https://free.bedrijfsdata.nl/v1.1/kvk?kvk=<nr>` (undocumented; in use until OpenKvK v3 replaces it); cache only | `docs/specs/bedrijfsdata-kvk/PROVENANCE.md` |
| Bank statement formats | ISO 20022 camt.053.001.02 and .001.08 XSDs, the Betaalvereniging IG camt.053 v2.0 and v1.1, the camt.053 descriptions of ABN AMRO, de Volksbank (ASN, SNS, RegioBank), Triodos, ING and Rabobank, ING's MT940/MT942 description and Codification Annex, and Rabobank's transaction sort codes (editions in the provenance); cache only | `docs/specs/bank-formats/PROVENANCE.md` |
| Berlin Group NextGenPSD2 XS2A Framework | OpenAPI 1.3.16 (2025-11-27; Implementation Guidelines 1.3.16, not vendored); the PSD2 aggregator is not chosen (`docs/research/psd2-aggregators.md`) | `docs/specs/berlin-group-nextgenpsd2/PROVENANCE.md` |

### Framework documentation

| Item | Pin | Repeated in |
|---|---|---|
| Laravel for Rust documentation | the Markdown bundled in `laravel-rust` 0.4.0 (the locked crate) | `docs/specs/laravel-rust-docs/PROVENANCE.md` |

## Corpora

A corpus is pinned by commit, immutable publication or checksum, never by a
moving tag or a `latest` URL, and vendored by a committed
`scripts/vendor/*.sh` with a `PROVENANCE.md`. Each script reads its pin from
this table; its `--check` reads the `PROVENANCE.md` back and hashes the
vendored bytes again, and `scripts/checks/versions.sh` runs every `--check`.

### Security, identity and cryptography corpora

| Item | Pin | Repeated in |
|---|---|---|
| OpenID Connect Core 1.0 document | `openid-connect-core-1_0-errata2.html` sha256 `4d016752a645e8a3c259baa4173b5a90cb6c82898ce868fc8444adde262a5aed` (the edition `openid-connect-core-1_0.html` serves; OpenID Foundation notice) | `scripts/vendor/openid-connect.sh`, `docs/specs/openid-connect-core/PROVENANCE.md` |
| OpenID Connect Discovery 1.0 document | `openid-connect-discovery-1_0-errata2.html` sha256 `0401a07b35de50e914e195aa2c3c64cc4f6542464381c885d24a2623fbf75ec2` (the edition `openid-connect-discovery-1_0.html` serves; OpenID Foundation notice) | `scripts/vendor/openid-connect.sh`, `docs/specs/openid-connect-discovery/PROVENANCE.md` |
| OpenID Connect RP-Initiated Logout 1.0 document | `openid-connect-rpinitiated-1_0-final.html` sha256 `246432dafaa5556d896fa9b9ae4284b213ff6921b33478ed3b46bd6bd4aab804` (the edition `openid-connect-rpinitiated-1_0.html` serves; OpenID Foundation notice) | `scripts/vendor/openid-connect.sh`, `docs/specs/openid-connect-rpinitiated/PROVENANCE.md` |
| OpenID Connect Back-Channel Logout 1.0 document | `openid-connect-backchannel-1_0-errata1.html` sha256 `3b5c933d5269047b39a65166d5c4d8ff6852b06451f54ed2531b8f97299fdc50` (the edition `openid-connect-backchannel-1_0.html` serves; OpenID Foundation notice) | `scripts/vendor/openid-connect.sh`, `docs/specs/openid-connect-backchannel/PROVENANCE.md` |
| OWASP ASVS source | `OWASP/ASVS` tag `v5.0.0_release` commit `5cf9b032440be53ce345ab3c130fda46ba1ce7a2` (the 5.0.0 release; path `5.0/en` and `LICENSE.md`; CC BY-SA 4.0) | `scripts/vendor/owasp-asvs.sh`, `docs/specs/owasp-asvs/PROVENANCE.md` |
| OWASP Cheat Sheet Series source | `OWASP/CheatSheetSeries` commit `28f30c5c8134247c19ae4a0e7c7826365ceb92d7` (the head of `master` on 2026-12-14; the sheets the script lists and `LICENSE.md`; CC BY-SA 4.0) | `scripts/vendor/owasp-cheatsheets.sh`, `docs/specs/owasp-cheatsheets/PROVENANCE.md` |
| OWASP Top 10 source | `OWASP/Top10` commit `3a31f35346c3f4e90f350395124382fa53af2afe` (the head of `master` on 2026-12-16; `2025/docs/en` and `LICENSE`; CC BY-SA 4.0) | `scripts/vendor/owasp-top10.sh`, `docs/specs/owasp-top10/PROVENANCE.md` |
| OWASP API Security Top 10 source | `OWASP/API-Security` commit `33cea37b2ffde3e2e62f6b5d79a029a22a846633` (the head of `master` on 2026-12-16; `editions/2023/en` and `LICENSE`; CC BY-SA 4.0) | `scripts/vendor/owasp-top10.sh`, `docs/specs/owasp-top10/PROVENANCE.md` |
| NIST FIPS 203 document | `https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.203.pdf` sha256 `fe1f12f32a7e44ec9fdebbf400cda843a40b506dee676725234dc6f7923b6cac` (DOI 10.6028/NIST.FIPS.203; US government work, 17 U.S.C. 105) | `scripts/vendor/nist-pqc.sh`, `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST FIPS 204 document | `https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.204.pdf` sha256 `57239b9f84c03227eda3ca0991204dc7764c79af9ce2e6824eda774918d46b6b` (DOI 10.6028/NIST.FIPS.204; US government work, 17 U.S.C. 105) | `scripts/vendor/nist-pqc.sh`, `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST FIPS 205 document | `https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.205.pdf` sha256 `8ef34228276f3386d23cb0da8c14592b8cfb0db3358016bba64df7a004f8d13d` (DOI 10.6028/NIST.FIPS.205; US government work, 17 U.S.C. 105) | `scripts/vendor/nist-pqc.sh`, `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST SP 800-227 document | `https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-227.pdf` sha256 `41e427a461c1ae0ceed2a68dc29507400983d1d495c35631306d0f4803ca4614` (DOI 10.6028/NIST.SP.800-227; US government work, 17 U.S.C. 105) | `scripts/vendor/nist-pqc.sh`, `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST IR 8547 document | `https://nvlpubs.nist.gov/nistpubs/ir/2026/NIST.IR.8547.pdf` sha256 `3049cdfdd7c20417cf588a3d55ace6e8813982d1499502b7ef69e9593b2dc280` (Transition to Post-Quantum Cryptography Standards, final, October 2026; US government work, 17 U.S.C. 105) | `scripts/vendor/nist-pqc.sh`, `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST FIPS 197 document | `https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.197-upd1.pdf` sha256 `62c86eb567f13edb8f71826e985da870b04ef6381634f303cdb16e84d47becd1` (Advanced Encryption Standard, update 1 of May 2023; DOI 10.6028/NIST.FIPS.197-upd1; US government work, 17 U.S.C. 105) | `scripts/vendor/nist-pqc.sh`, `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST SP 800-38D document | `https://nvlpubs.nist.gov/nistpubs/Legacy/SP/nistspecialpublication800-38d.pdf` sha256 `d99f3921ccebca049e7522426553aba071dae14ec3d5b6041e8c111a6cb57bba` (Galois/Counter Mode (GCM) and GMAC, November 2007; US government work, 17 U.S.C. 105) | `scripts/vendor/nist-pqc.sh`, `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST SP 800-63B-4 document | `https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-63B-4.pdf` sha256 `d9ab89576b5ae2cfb3ba37781110788dea27a85a5079496dbfc1a79834670afd` (Digital Identity Guidelines: Authentication and Authenticator Management, July 2025; DOI 10.6028/NIST.SP.800-63B-4; US government work, 17 U.S.C. 105) | `scripts/vendor/nist-pqc.sh`, `docs/specs/nist-pqc/PROVENANCE.md` |
| NIST SP 800-63C-4 document | `https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-63C-4.pdf` sha256 `dce901711d044dcdd672fe28c2b012558786db0532e634bd65fa9506f88b3cdb` (Digital Identity Guidelines: Federation and Assertions, July 2025; DOI 10.6028/NIST.SP.800-63C-4; US government work, 17 U.S.C. 105) | `scripts/vendor/nist-pqc.sh`, `docs/specs/nist-pqc/PROVENANCE.md` |
| Web standard webauthn-3.html | `https://www.w3.org/TR/2026/REC-webauthn-3-20260825/` sha256 `157030c980d44a3ce4b1ec5bcfaa16790c7dfefac20709af6ed2b11c7120970b` (W3C Web Authentication Level 3, Recommendation of 2026-08-25; W3C Software and Document License) | `scripts/vendor/web-standards.sh`, `docs/specs/web-standards/PROVENANCE.md` |
| Web standard xml-1.0-fifth-edition.html | `https://www.w3.org/TR/2008/REC-xml-20081126/` sha256 `f58a4b9e1e5b8bac13fb55c4e5c7c8c5e2c176aa45ee68e2f1ab2498511927ec` (W3C XML 1.0 Fifth Edition, Recommendation of 2008-11-26; W3C document license) | `scripts/vendor/web-standards.sh`, `docs/specs/web-standards/PROVENANCE.md` |
| Web standard iana-cose.xml | `https://www.iana.org/assignments/cose/cose.xml` sha256 `bebb64ce5d0927b8d1da60ca8ad7518b4b48e3a74936becafb6b9334cc50bb2a` (IANA COSE registries, last updated 2026-11-13; CC0 1.0) | `scripts/vendor/web-standards.sh`, `docs/specs/web-standards/PROVENANCE.md` |
| Web standard w3c-software-and-document-license.html | `https://www.w3.org/copyright/software-license-2023/` sha256 `249178c0c4809e8b79368694dcb50d1cd768e13baac054bf74621af345b7cb42` (the licence Web Authentication Level 3 links) | `scripts/vendor/web-standards.sh`, `docs/specs/web-standards/PROVENANCE.md` |
| Web standard w3c-document-license.html | `https://www.w3.org/copyright/document-license-2023/` sha256 `4737e4d64d660e9cb653c0e8620f6ce3874a873f209f440323b1d1e9ccb14071` (the licence XML 1.0 links, by redirect) | `scripts/vendor/web-standards.sh`, `docs/specs/web-standards/PROVENANCE.md` |
| NCSC-NL TLS guidelines document | `https://www.ncsc.nl/api/media/sites/default/files/TLS%20guidelines%202026-12%20NL%20v1.0.pdf` sha256 `722ff4099edceac0045c3a45de0f226e9f0297f2a4abfbacd758d5107e0669cc` (cache only, fetched into `.vendor-cache/ncsc-tls/`; no copy committed) | `scripts/vendor/ncsc-tls.sh`, `docs/specs/ncsc-tls/PROVENANCE.md` |
| RFC 3207 | SMTP Service Extension for Secure SMTP over Transport Layer Security, sha256 `b004a203791a1ca664d39a49d73369f88f5f3870486a6639e3f833df2118e4ac` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 3986 | Uniform Resource Identifier (URI): Generic Syntax, sha256 `3102dae4b68cebe40337730312fcb612297b8928547267e8b3d1ee6002b2d683` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 5321 | Simple Mail Transfer Protocol, sha256 `7d560eddff1b213c17d4e1e5f95005728b2f05bc2b3947f0fcc91717c6707634` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 5869 | HMAC-based Extract-and-Expand Key Derivation Function (HKDF), sha256 `7a40eb3835b35fc947eb12a2ed614db079d43b26e50dbc537c31fba16397089c` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 6749 | The OAuth 2.0 Authorization Framework, sha256 `f204fc8661d6c92d2ec6e0b54808f961a9ad26e792f57f312d9528335519bd71` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 6750 | The OAuth 2.0 Authorization Framework: Bearer Token Usage, sha256 `9dc385cf4ecdd85024e5a95e447ede9230e11700bf35251906b25b37557d604b` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 7009 | OAuth 2.0 Token Revocation, sha256 `b2f346d5a87ba9d7f09047901257a65f7ac0b26352095969c25821afab447829` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 7515 | JSON Web Signature (JWS), sha256 `ecbf84674118e62526511c1237e1deaa86aada86d25b247623a2a7e04ae62e40` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 7517 | JSON Web Key (JWK), sha256 `681c19b92a85068716b7e89c5815aa821bd3f11c755ff1c641b40ae9851bb33c` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 7518 | JSON Web Algorithms (JWA), sha256 `9a9ae524b09ea700ad3f189bac115df95ba69af84b26ffdbe3cdfb8d2152b1fc` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 7519 | JSON Web Token (JWT), sha256 `fecd930e9ccf2276b95c0017c6c4ff5d09352e4bc3c7629946447894e0f97248` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 7636 | Proof Key for Code Exchange by OAuth Public Clients, sha256 `1972e5d81cbaba7066cfd46374207bc2b4546b085ed5dd9b034e79e023e0ca31` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 7662 | OAuth 2.0 Token Introspection, sha256 `2b7d688cb849f093e860557ac97e6cddac2556d69a4386561b22cdf97bf13657` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 7748 | Elliptic Curves for Security, sha256 `279ca0ecc5e92e2962e27b846986aeb74729d9dd34bd4a04a362f80dcb596ad3` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 8176 | Authentication Method Reference Values, sha256 `1ce9b7b6b8af9871b6e03c03c59537c17e10f678546cd2742efbee8a5aa116da` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 8414 | OAuth 2.0 Authorization Server Metadata, sha256 `16c816e4e0fdbffb7e910ff3017867bf39debe9cb7f52f5cbc508a052ed660e8` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 8725 | JSON Web Token Best Current Practices, sha256 `737b7013a2495dcfd5481cf4c57c87e2455d537c4cec1140c9096a71fcef0812` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 9068 | JSON Web Token (JWT) Profile for OAuth 2.0 Access Tokens, sha256 `68d3ff3910c0f2340fd7b93b430e00053da845b6eebe095ebef0c8bfda5e14c5` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 9110 | HTTP Semantics, sha256 `21c1cdce6ab0e5509b04d84a28000836c7a087cf786efe6f04877ebfff47232a` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 9180 | Hybrid Public Key Encryption, sha256 `f45a8b7c30231b26d668b1e8168074e5ab514b174d656b67e859895117f1f8f6` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 9207 | OAuth 2.0 Authorization Server Issuer Identification, sha256 `c9c17b9824315aca9bda5c0b5e3627cb24aa28d54324292f3761006209b705fd` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 9449 | OAuth 2.0 Demonstrating Proof of Possession (DPoP), sha256 `3842c58e1f6043389416023b9bb8d765048266024982fbbd90640e05943f4e13` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 9700 | Best Current Practice for OAuth 2.0 Security, sha256 `9919d061d40a97886ca866b51c69389b6c81c65cd4b979056c14fdbebfcf622a` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 9846 | The Transport Layer Security (TLS) Protocol Version 1.3, sha256 `b1bee06a814f92ca4677c85b97519be53869b2bf8edc79ade955fb51c0402b17` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 9864 | Fully-Specified Algorithms for JSON Object Signing and Encryption (JOSE) and CBOR Object Signing and Encryption (COSE), sha256 `0f9b6dd26b3285fd9fe7f7e0a82e684d06512dee642703d51c6f88a7b0edaa2b` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 9954 | Hybrid Key Exchange in TLS 1.3, sha256 `db5b9f76fa7182dd02e05e1e0640f095cb51ccc8dd035fca38d66f9189d55ad0` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 9964 | ML-DSA for JSON Object Signing and Encryption (JOSE) and CBOR Object Signing and Encryption (COSE), sha256 `8c42035b948301b197d431de8b3f40019bdaa3bb40150dc523306923948f34cf` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |
| RFC 10024 | Post-Quantum Traditional (PQ/T) Hybrid Key Agreement Mechanisms for TLS 1.3, sha256 `5efcfacef53549ec4ff57450dfec28085b34cf3f34d829c541c0ddbe19230dfe` | `scripts/vendor/rfcs.sh`, `docs/specs/rfc/PROVENANCE.md` |

### Dutch fiscal and legal corpora

| Item | Pin | Repeated in |
|---|---|---|
| BWB BWBR0002629 | `BWBR0002629` toestand `2026-01-01_0` sha256 `81607ff1ce9ff33940a875cb8c30afcbde1658f84764d1b6c582764765dc0c35` (Wet op de omzetbelasting 1968; tax year 2026; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002633 | `BWBR0002633` toestand `2026-01-01_0` sha256 `d9457605b9083eb6cd8e6af141cf7607d90eb406d3a428ba95775e51ebcafbed` (Uitvoeringsbesluit omzetbelasting 1968; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002634 | `BWBR0002634` toestand `2026-04-01_0` sha256 `8868d06800c65a0f10c6331671977893f64224af6f45f6d99fb90c9dc057761b` (Uitvoeringsbeschikking omzetbelasting 1968; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002672 | `BWBR0002672` toestand `2026-01-01_0` sha256 `fd356a624ac95ed29cd21dd2326f50ccbac7577c15791e3dab18c8a936b1aea1` (Wet op de vennootschapsbelasting 1969; tax year 2026; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002320 | `BWBR0002320` toestand `2026-10-01_0` sha256 `b9b8ea867dd6a4c0b69d3d15f5395db0317f7d11af38588bc0d15987e4a8fa28` (Algemene wet inzake rijksbelastingen; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0006736 | `BWBR0006736` toestand `2026-01-01_0` sha256 `12ede4d579cbf32247d14479f5e06c536ab7ae6ed177b9bcb3af52fa17b8a930` (Uitvoeringsregeling Algemene wet inzake rijksbelastingen 1994; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002471 | `BWBR0002471` toestand `2026-10-08_0` sha256 `cb25e3ac6d6eab65740025bf8e49d190947f51ebeccf02e3f8f5c1911a834edd` (Wet op de loonbelasting 1964; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0028236 | `BWBR0028236` toestand `2026-09-01_0` sha256 `d6c1b38335d788645248e7c6436fce2df88116737287138532a861fe410220f8` (Uitvoeringsregeling loonbelasting 2011; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0003648 | `BWBR0003648` toestand `2015-11-01_0` sha256 `64bab74c469ca81a2f05607d8dc0897280e5e667ffc510e9a0a64362de47de1f` (Besluit modellen jaarrekening; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0021777 | `BWBR0021777` toestand `2025-07-16_0` sha256 `0466ee54b66b0ddee51c8aff87071e8ad99b63a2024a04462e44a38a2f11f33a` (Handelsregisterwet 2007; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0024067 | `BWBR0024067` toestand `2026-10-24_0` sha256 `113daa7aab8a354efc4027b3183f4728261945a2056114edfd428d05ebeac998` (Handelsregisterbesluit 2008; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0020368 | `BWBR0020368` toestand `2026-09-29_0` sha256 `ce803270901f8b3d11b38897cd90214c157e1c6f4ef54fcf1fef3f143921097a` (Wet op het financieel toezicht; for the PSD2 AIS question only; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0001886 | `BWBR0001886` toestand `2026-01-01_0` sha256 `e90b201ad0e473d3245443bc43728241aa17770042b3e7dfb7c9ca040f10c2c5` (Auteurswet; art. 11 is the reuse basis of this corpus; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| EU CELEX 32016R0679 | `https://publications.europa.eu/resource/cellar/3e485e15-11bd-11e6-ba9a-01aa75ed71a1.0017.03/DOC_1` sha256 `47da4f0697695d87067c6a2ed58659768adce12b0657da9efc51c3a8a305f37d` (Verordening (EU) 2016/679, AVG/GDPR; OJ L 119, 4.5.2016, Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32015L2366 | `https://publications.europa.eu/resource/cellar/dd85ef2e-a953-11e5-b528-01aa75ed71a1.0016.03/DOC_1` sha256 `a7652a2fd15843a68cff9a51945714868a3f55700f50a83ea6af39db5a2281bc` (Richtlijn (EU) 2015/2366, PSD2; OJ L 337, 23.12.2015, Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32018R0389 | `https://publications.europa.eu/resource/cellar/28c2f705-268d-11e8-ac73-01aa75ed71a1.0016.03/DOC_1` sha256 `e852023ae4b742e0d708b637b6683a6628d56cdf2c261ec6ad5beb3fcfed5a9f` (Gedelegeerde Verordening (EU) 2018/389, PSD2 RTS on SCA and secure communication; OJ L 69, 13.3.2018, Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32010R0904 | `https://publications.europa.eu/resource/cellar/aa43e4f2-2557-4db6-b774-9e732f091a43.0022.02/DOC_1` sha256 `3e5bc8005de1e746220c110d5dcbac1456f5fe19b9650256b46469d234237ba0` (Verordening (EU) nr. 904/2010, administrative cooperation on VAT; art. 31 is the legal basis of VIES btw-id confirmation; original OJ text, later amended; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32011D0833 | `https://publications.europa.eu/resource/cellar/cb76d4a0-c886-40bd-99d7-8db018a723d0.0011.03/DOC_1` sha256 `f043f4db74063779555f4dd4cfdfa219c31c2a6ca66c9c35310eade43e161bc7` (Besluit 2011/833/EU on the reuse of Commission documents: the reuse terms of this corpus) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32016R0679R(02) | `https://publications.europa.eu/resource/cellar/683d5816-5e52-11e8-ab9c-01aa75ed71a1.0017.03/DOC_1` sha256 `b66d8f78082f73c09e53afaff7eca51f0b1e685f9c514605e961e423ccf9e925` (Rectificatie van Verordening (EU) 2016/679, AVG, of 23.5.2018, Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32016R0679R(03) | `https://publications.europa.eu/resource/cellar/1b20ec09-7c8c-11eb-9ac9-01aa75ed71a1.0010.03/DOC_1` sha256 `7dbe039dbcbc7822f804124e192ffc9526cd38c83d4dc6b29087f6df09ed1214` (Rectificatie van Verordening (EU) 2016/679, AVG, of 4.3.2021, Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32023R1543 | `https://publications.europa.eu/resource/cellar/1b9e472a-2ce3-11ee-95a2-01aa75ed71a1.0017.03/DOC_1` sha256 `8861b660a0876e188ebf4b7ae99b55da1726cca7a28a71036441fc27453fee32` (Verordening (EU) 2023/1543, e-Evidence; OJ L 191, 28.7.2023, Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32023R1543R(02) | `https://publications.europa.eu/resource/cellar/5c139e85-7e57-11f1-bf5e-01aa75ed71a1.0017.03/DOC_1` sha256 `7a2f53ade60e8fbfb7d73303092f3a7602f73f0a0a2d78f1a03ade437c978528` (Rectificatie van Verordening (EU) 2023/1543 of 13.7.2026, Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32023L1544 | `https://publications.europa.eu/resource/cellar/3a2d3206-2ce4-11ee-95a2-01aa75ed71a1.0017.03/DOC_1` sha256 `0f86a78d7eed20beec0a4a6bb2658ec392d230573e60025ca0c112b36c124e39` (Richtlijn (EU) 2023/1544, legal representatives for e-Evidence; OJ L 191, 28.7.2023, Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32021D0915 | `https://publications.europa.eu/resource/cellar/2b85eb9d-c72b-11eb-a925-01aa75ed71a1.0017.03/DOC_1` sha256 `56a32fc4a7892b6ae54015e7cc91b04efd66e271dc83b54cf5130586fe763c5e` (Uitvoeringsbesluit (EU) 2021/915, standard contractual clauses for processors; Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32021D0915R(01) | `https://publications.europa.eu/resource/cellar/8d4c4390-94f1-11f0-97c8-01aa75ed71a1.0001.03/DOC_1` sha256 `6ed48ec6162b8b55fe9d67867e7dc5290b4811201cdb46bbc7803ad2910a957e` (Rectificatie van Uitvoeringsbesluit (EU) 2021/915 of 19.9.2025, Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| EU CELEX 32006L0112 | `https://publications.europa.eu/resource/cellar/ded2ee9c-f30e-4ed1-ab74-b2b7d7a7a6b6.0015.03/DOC_1` sha256 `98bfc052df41933f18b85db14d27357e7c562f79df9b586f132241810241491e` (Richtlijn 2006/112/EG, the btw directive; original OJ text, later amended; Dutch; Decision 2011/833/EU reuse) | `scripts/vendor/eur-lex.sh`, `docs/specs/eur-lex/PROVENANCE.md` |
| Belastingdienst guidance pages | tree sha256 `5e9695993702f785a73d87ef678ca26b40a047e78decd5d5325d9e06b7532169` (the 34 belastingdienst.nl and odb.belastingdienst.nl pages `scripts/vendor/belastingdienst.sh` pins by URL and sha256, each hashed with its WordPress nonce blanked; CC0 for text) | `scripts/vendor/belastingdienst.sh`, `docs/specs/belastingdienst/PROVENANCE.md` |
| Belastingdienst ODB OB aangifte 2026 | `https://odb.belastingdienst.nl/wp-content/uploads/2026/07/Omzetbelasting-Aangifte-2026-NT20_20251210-v09.zip` sha256 `17ef4a570522dac3d0a1119b384fb2844c6712a9d0b706f8fdcdb66f066b5c77` (OB aangifte and suppletie for tijdvakken in 2026, NT20; ZIP cached, xml/csv/xlsx/html members committed; CC0 for text) | `scripts/vendor/belastingdienst.sh`, `docs/specs/belastingdienst/PROVENANCE.md` |
| Belastingdienst ODB OB aangifte 2027 | `https://odb.belastingdienst.nl/wp-content/uploads/2026/10/Omzetbelasting-Aangifte-2027-NT21_20261209-v03.zip` sha256 `39438ab94ad1a54a9786684964c4e1fdd588356c1893ee4fea6072d26ee9af08` (OB aangifte and suppletie for tijdvakken in 2027, NT21; ZIP cached, machine-readable members committed; CC0 for text) | `scripts/vendor/belastingdienst.sh`, `docs/specs/belastingdienst/PROVENANCE.md` |
| Belastingdienst ODB VPB aangifte 2026 | `https://odb.belastingdienst.nl/wp-content/uploads/2026/11/VPB-Aangifte-2026-NT21_20261209-v06.zip` sha256 `9bd3d3c588eeca46dac31f0d99eeb64380a6afff1bb48d5d6c36e7708fbb3f1f` (VPB aangifte over 2026, NT21, with the gegevensspecificaties in RegelSpraak and the parameters sheet; ZIP cached, machine-readable members committed; CC0 for text) | `scripts/vendor/belastingdienst.sh`, `docs/specs/belastingdienst/PROVENANCE.md` |
| SBR NT21 (SBR) | `https://www.sbr-nl.nl/sites/default/files/bestanden/taxonomie/NT21_20261217%20%28SBR%29.zip` sha256 `ad039facd0a5de0a8ce9042d501662734d63de01953666b4844fcb88276c94d2` (Nederlandse Taxonomie NT21, release 2026-12-17 package; OB aangifte 2027, VPB aangifte 2026, KVK jaarverantwoording 2026; cache only, no licence granted) | `scripts/vendor/sbr-nt.sh`, `docs/specs/sbr-nt/PROVENANCE.md` |
| SBR RGS 3.9 | `https://www.referentiegrootboekschema.nl/sites/default/files/kennisbank/Definitieve%20versie%20RGS%203.9.xlsx` sha256 `c8984a1ed09bffcbcaa79deea1339ddeeca63330522935570fee458b25d99c49` (Referentie Grootboekschema 3.9 final, 2026-12-11; cache only, no terms stated) | `scripts/vendor/sbr-nt.sh`, `docs/specs/sbr-nt/PROVENANCE.md` |
| VIES checkVatService WSDL | `https://ec.europa.eu/taxation_customs/vies/checkVatService.wsdl` sha256 `a5de093d23585cb3ff4d6c2a4367ba6003de48b428e30bb99548f2d184829279` (SOAP contract of the btw-id check, Verordening 904/2010 art. 31; cache only, no terms stated) | `scripts/vendor/vies.sh`, `docs/specs/vies/PROVENANCE.md` |
| VIES checkVatTestService WSDL | `https://ec.europa.eu/taxation_customs/vies/checkVatTestService.wsdl` sha256 `e4486616e3b4c6132886b79327cf3df819f7bb91c90cbbe90863323628de878d` (the test service; cache only) | `scripts/vendor/vies.sh`, `docs/specs/vies/PROVENANCE.md` |
| VIES REST OpenAPI | `https://ec.europa.eu/assets/taxud/vow-information/swagger_publicVAT.yaml` sha256 `f8e15e184c009da31bcceb01be494aaf79cbb6b8f770c1ec680695eadd8848d5` (Swagger 2.0 contract "Vies on-the-Web Endpoint" 1.0.0; cache only) | `scripts/vendor/vies.sh`, `docs/specs/vies/PROVENANCE.md` |
| RJ 640 Organisaties-zonder-winststreven | withheld: no edition licensed yet (RJ-bundel editie 2026 for boekjaren from 2026-01-01; Wolters Kluwer, paid; cited by paragraph only) | `scripts/vendor/rj.sh`, `docs/specs/rj/PROVENANCE.md` |
| RJk C1 Kleine organisaties-zonder-winststreven | withheld: no edition licensed yet (RJk-bundel editie 2026 for boekjaren from 2026-01-01; Wolters Kluwer, paid; cited by paragraph only) | `scripts/vendor/rj.sh`, `docs/specs/rj/PROVENANCE.md` |
| BWB BWBR0003045 | `BWBR0003045` toestand `2026-07-01_0` sha256 `7222fe9dcb06a94bccd5b44d1d74eb3b98ff35feac20c2ba098c4a7e8c026b2b` (Burgerlijk Wetboek Boek 2, one BWB text; in scope Titel 1 (art. 2:10 administratieplicht), Titel 2 verenigingen (art. 2:26-2:52) and Titel 9 jaarrekening; Titel 6 stichting is out of scope, verenigingen only; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0005291 | `BWBR0005291` toestand `2025-07-01_0` sha256 `3219b4ad62af9a7582ed288d0c7f911e3d87c0bedecb69623e9e6ea84de1834b` (Burgerlijk Wetboek Boek 3; art. 3:15a, 3:307; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0005289 | `BWBR0005289` toestand `2026-12-09_0` sha256 `ca2c8913d8e25a662d853d14a29dace4f9904c01a1dcaaedaa2aeb6a25d2d850` (Burgerlijk Wetboek Boek 6; art. 6:227a; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0001903 | `BWBR0001903` toestand `2026-07-01_0` sha256 `3999e80492382c653f4d4a6e79518d129aa2869c8318abfa7fc771e70bb4ae35` (Wetboek van Strafvordering; demands for data (4.14); no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0001854 | `BWBR0001854` toestand `2026-07-01_0` sha256 `7b9db513dc9854c7cc093ad966030f584337319bdc8d6ee634d8c00065a0a284` (Wetboek van Strafrecht; art. 272, breach of the secrecy Sv 126bb lid 5 imposes; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0040940 | `BWBR0040940` toestand `2026-09-01_0` sha256 `3c251b75faaa79bf1c356cb55550f9c1745ac47398438f5da18734642b6b8d3a` (Uitvoeringswet AVG; art. 46 (BSN); no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0009950 | `BWBR0009950` toestand `2026-08-15_0` sha256 `df5fc2c227caa9fd587f31493a1dc3f84b2bea0ea5b9dc633eccde63e6acd4b1` (Telecommunicatiewet; art. 11.7a (cookies); no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0024282 | `BWBR0024282` toestand `2026-07-01_0` sha256 `b6ee6fad70c3cd114920b696bce35d1c7b6e74dd933e0b9c02b06bf248a4ef95` (Wwft; the bestuurswissel checklist; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0041193 | `BWBR0041193` toestand `2026-04-30_0` sha256 `a8583614d2b71829a5fbaff6ef07a38bb99d53162562b099250448d20e91c83b` (Uitvoeringsbesluit Wwft 2018; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002458 | `BWBR0002458` toestand `2025-02-12_0` sha256 `3768144fb4ef6373ca039e7a672377c66b088d849643c154af5a9d640a8ad044` (Alcoholwet; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0045211 | `BWBR0045211` toestand `2026-01-01_0` sha256 `91c9ab668225601dd2822d375a8c05f1e1486220f3705b064412bc3aed858367` (Alcoholbesluit; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002471 2024 | `BWBR0002471` toestand `2024-01-01_1` sha256 `fc6b6cd63b7744c70573858fffda2e7d165a9d626348c92e44c3a6d895631b29` (Wet op de loonbelasting 1964, tax year 2024 to 2024-09-30; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002471 2024-10 | `BWBR0002471` toestand `2024-10-01_2` sha256 `a41f4841408c28d4aa65cf532949f56672b46f1b31e5a60731c51762f467b1b3` (Wet op de loonbelasting 1964, from 2024-10-01 in tax year 2024; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002471 2025 | `BWBR0002471` toestand `2025-01-01_1` sha256 `db093fd2d04a7154c1e814de49f88cdb17e2ff7e5baede06f2a701ab11c9aa4f` (Wet op de loonbelasting 1964, tax year 2025; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002471 2026 | `BWBR0002471` toestand `2026-01-01_2` sha256 `e4dce1dbf54da22b2268fb57dd18bd77e901529aae0b6e5b67b8b903420b3b86` (Wet op de loonbelasting 1964, tax year 2026 to 2026-02-20; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002471 2026-02 | `BWBR0002471` toestand `2026-02-21_1` sha256 `516964643282c05b3eeb9d242dc32f3aff26744d59cb0e1aed4a51e0a83d9671` (Wet op de loonbelasting 1964, from 2026-02-21 in tax year 2026 to 2026-10-07; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0002489 | `BWBR0002489` toestand `2026-01-01_0` sha256 `1eddf91ebce1994d566d9683df67fffe8f2c6050d6dd879c9ba94f0458a60635` (Uitvoeringsbesluit loonbelasting 1965; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |
| BWB BWBR0012066 | `BWBR0012066` toestand `2026-01-01_0` sha256 `74e933ee7f096786e6563eed90f59f0542805fa18347c6edc2dbca4ddac73536` (Uitvoeringsbesluit inkomstenbelasting 2001; art. 22a; no copyright, Auteurswet art. 11) | `scripts/vendor/wetten-overheid.sh`, `docs/specs/wetten-overheid/PROVENANCE.md` |

### Integration corpora

| Item | Pin | Repeated in |
|---|---|---|
| Mollie OpenAPI source | `mollie/openapi` commit `2e36b66aa7cfc1528e4c94ef5ceb98aa381f416b` (the head of `main` on 2026-12-14; `specs.yaml` and `README.md`; `info.license` CC BY-NC-SA 4.0, so cache only in `.vendor-cache/mollie-api/`), cache sha256 `7fd4044832b23be203290232dcea1afd29d214d019325dd3b6363946ee7a39be` | `scripts/vendor/mollie-api.sh`, `docs/specs/mollie-api/PROVENANCE.md` |
| Mollie documentation pages | 16 docs.mollie.com pages in their `.md` form (Connect and OAuth, permissions, authentication, idempotency, rate limiting, errors, webhooks; the list is in the script; no licence stated, so cache only in `.vendor-cache/mollie-docs/`), cache sha256 `a9266c97c9ac0b048abc82451402d3a18932945caaf2afcb38942c547990b623` | `scripts/vendor/mollie-api.sh`, `docs/specs/mollie-docs/PROVENANCE.md` |
| Congressus API OpenAPI document | `https://api.congressus.nl/v30/openapi.json` (OpenAPI 3.0.2, `info.version` 3.0, API v30; the terms reserve all rights, so cache only in `.vendor-cache/congressus-api/`), cache sha256 `975b523ddbdfde665c003cf23de66a39ba5228df6155b53938408a6bbe4dd340` | `scripts/vendor/congressus-api.sh`, `docs/specs/congressus-api/PROVENANCE.md` |
| KvK API documents | `https://developers.kvk.nl/cms/api/uploads/` `api_zoeken.yaml`, `api_basisprofiel.yaml`, `api_vestigingsprofiel.yaml`, `kvk-api-agreement.pdf` and the Gebruiksvoorwaarden PDF (no licence for the documents, so cache only in `.vendor-cache/kvk-api/`), cache sha256 `a3291d61951a8a976be137b18e4b63eb1445b7371f6de19d1c0980d53d587855` | `scripts/vendor/kvk.sh`, `docs/specs/kvk-api/PROVENANCE.md` |
| OpenKvK v3 documentation captures | Internet Archive captures of overheid.io `documentatie/v3/openkvk` (20261209163658), `documentatie`, `algemene-voorwaarden` and `abonnementen` (2026081208xxxx; the timestamps are in the script; no licence for the pages, so cache only in `.vendor-cache/openkvk/`), cache sha256 `3fa8cd67abb85169fd9bdd01148099d143b53cb8c64af927f304c94838e496ea` | `scripts/vendor/kvk.sh`, `docs/specs/openkvk/PROVENANCE.md` |
| bedrijfsdata.nl free KvK endpoint | `https://free.bedrijfsdata.nl/v1.1/kvk` has no documentation or terms; the cache holds the operator's `https://www.bedrijfsdata.nl/algemene-voorwaarden/` only (cache only in `.vendor-cache/bedrijfsdata-kvk/`), cache sha256 `3fcfc95863edbc072f2e50db82c18556cec0a1ed7492d9b14586c0717af76d8c` | `scripts/vendor/kvk.sh`, `docs/specs/bedrijfsdata-kvk/PROVENANCE.md` |
| Bank statement format sources | 20 files from iso20022.org, betaalvereniging.nl, ABN AMRO, ASN Bank, SNS, RegioBank, Triodos, assets.ing.com and media.rabobank.com (the list is in the script; no licence granted, so cache only in `.vendor-cache/bank-formats/`), cache sha256 `93dfc05dbb28b0d541e8debc4ee62f10b6904c1802b0c634ce98ac19cbaeb1a9` | `scripts/vendor/bank-formats.sh`, `docs/specs/bank-formats/PROVENANCE.md` |
| Berlin Group NextGenPSD2 source | `the-berlin-group/nextgenpsd2` (GitLab) commit `1df06aea61492917653218cf564db99fd57e24a8` (2025-12-08, "Publish Core PSD2 Compliance v1.3.16", the head of `main` on 2026-12-14; the Core OpenAPI 1.3.16, `LICENCE` and `README.md`; OpenAPI CC BY 4.0, documents CC BY-ND 4.0), tree sha256 `b61e3b4e8a7c26ee013448fe12ad5feff877dc297477c36ad57416605db4179f` | `scripts/vendor/berlin-group.sh`, `docs/specs/berlin-group-nextgenpsd2/PROVENANCE.md` |

### Framework documentation corpora

| Item | Pin | Repeated in |
|---|---|---|
| Laravel for Rust crate documentation | `laravel-rust` version 0.4.0 checksum `5b62647ae8de7a8ac0e58e72da576e41f146a2f81f599bb2891bad48fd6b4c6f` (the `.crate` from crates.io that Cargo.lock resolves; upstream commit `4271251a0a4839c8698088f9e2f2137289a86450`, tag `v0.4.0`; `docs/`, `LICENSE.md`, `README.md`, `UPGRADE.md`; MIT), tree sha256 `993de47b6cbd18c61069901a212809df79dfdd53b9e4a48da17f9423967c1a0c` | `scripts/vendor/laravel-rust-docs.sh`, `docs/specs/laravel-rust-docs/PROVENANCE.md`, `Cargo.lock` |

### Frontend corpora

| Item | Pin | Repeated in |
|---|---|---|
| shadcn Tailwind CSS | `https://registry.npmjs.org/shadcn/-/shadcn-4.24.1.tgz` (`shadcn` 4.24.1, `dist/tailwind.css` and `LICENSE.md`; MIT), integrity `sha512-5IRU24q2tnvgbdSq8ETiubSkOUci+HmcnRSWrOa1e1pXeiFdSbYbHNMF6/6/lgJeX6EK5matRuWUSv2LwqIFcA==`, `tailwind.css` sha256 `4c371f7a1ff5d219ae2f7ff28bd256b4346fd546fe46fbae22092e57db2f0fae` | `scripts/vendor/shadcn-css.sh`, `resources/css/vendor/shadcn/PROVENANCE.md`, `resources/css/app.css` |
