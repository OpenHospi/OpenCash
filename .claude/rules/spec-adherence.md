<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Spec adherence (the published sources are the oracle)

OpenCash answers to these sources, never to memory and never to how another
bookkeeping package behaves. Each is vendored under `docs/specs/` at the
version `docs/VERSIONS.md` pins (`vendored-inputs.md`), and
`docs/ARCHITECTURE.md` cites them. The architecture document records what is
decided; where it disagrees with a source, the source wins and the document
changes (`official-specs-lead.md`).

1. **Dutch law** as published on wetten.overheid.nl, read at a dated
   version: Burgerlijk Wetboek Boek 2 (legal entities, the
   administratieplicht and bewaarplicht of art. 2:10, the annual accounts of
   Titel 9), the Algemene wet inzake rijksbelastingen (art. 52, the
   bewaarplicht for tax), the Wet op de omzetbelasting 1968, the Wet op de
   vennootschapsbelasting 1969 (the rules for verenigingen),
   the AVG/GDPR and the Uitvoeringswet AVG.
2. **The Belastingdienst's own publications and SBR:** the rates,
   exemptions, filing periods and forms for the year in question, and the
   Nederlandse Taxonomie (XBRL) for machine-readable reporting. These are
   the inputs of rules as code (`vendored-inputs.md`).
3. **Reporting guidance:** RJ 640 (organisations without a profit motive)
   is not licensed (owner, 2026-12-14) and is not cited by paragraph; the
   jaarrekening follows BW Boek 2 Titel 9.
4. **OWASP ASVS 5.0** (Level 2, Level 3 for crypto, sign-in and the tenant
   and admin boundary; `auth-security.md`), the
   OWASP Top 10:2025, the API Security Top 10 2023 and the Cheat Sheet
   Series (`auth-security.md`).
5. **OAuth and OpenID Connect:** RFC 6749, 6750, 7636 (PKCE), 7519 (JWT),
   8414, 8725, 9068, 9207 (`iss` in the response), 9700 (the OAuth security
   BCP), OpenID Connect Core 1.0 and Discovery 1.0.
6. **Post-quantum and symmetric cryptography:** NIST FIPS 203 (ML-KEM),
   FIPS 204 (ML-DSA), the IETF hybrid key exchange for TLS 1.3
   (X25519MLKEM768), RFC 9846 (TLS 1.3), NIST SP 800-38D (GCM)
   (`post-quantum.md`).
7. **The integration specifications:** the Mollie API reference, the
   Congressus API, the PSD2 regulatory technical standards and the API of
   the aggregator once chosen, the KvK lookup (free.bedrijfsdata.nl), and
   for the signed KvK extract eIDAS, ETSI EN 319 142-1, EN 319 412-5,
   TS 119 612, the Dutch trusted list and RFC 3161, 5280 and 5652.
8. **The documentation of the pinned tools:** the Markdown docs bundled
   with the installed `laravel-rust` crate (`laravel-rust.md`), and the
   official docs of Inertia, React, Tailwind, Vite Plus and PostgreSQL at
   the pinned versions. Never answer a tool question from memory.

## Hard rules

- **Read the governing section before you implement or review** a booking
  rule, a tax computation, a retention rule, a sign-in step, a key or
  signature operation or an integration call, and cite it (document and
  section) in a `// NOTE:` comment or the pull request.
- **Strict by default.** Input the source refuses is refused, with an error
  that names the field and the problem, and every refusal has a negative
  test.
- **A rule with a validity period carries it.** A tax rate, an exemption or
  a filing rule applies from and to the dates its source states, so a
  booking from an earlier year is judged by that year's rule.
- **Where the sources are silent or ambiguous,** the decision is a
  `research` issue with cited evidence, recorded in `docs/ARCHITECTURE.md`,
  and an `upstream-report` issue when the source itself needs fixing.
- **A requirement is not a source.** The draft requirements say what the
  owner wants built; they never override the law, and a gap in them is a
  question for the owner (`requirements-are-draft.md`).
- **Cite only durable references:** the sources above or official
  documentation. Never cite an internal Markdown file as the authority.
  "No specification governs this: our own design" is written only after
  the governing sources were searched and named.
- **Other implementations are prior art, never the oracle.** Another
  accounting package, a blog post or a forum answer is evidence at most.
- **Never claim a property no test or citation shows.**
