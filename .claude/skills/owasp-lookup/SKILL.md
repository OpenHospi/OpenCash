---
name: owasp-lookup
description: Finds the OWASP ASVS 5.0 requirement, Top 10:2025 or API Security Top 10 2023 category, or cheat sheet section for a security topic in the copies vendored under docs/specs/, and quotes it verbatim with its id and path. Use before designing, building or reviewing anything security-relevant (sign-in by issuer or passkey, sessions, tenant isolation, the admin boundary, encryption, webhooks, logging), or when a finding cites an ASVS id.
allowed-tools: Read, Grep, Glob, Bash(jq:*), Bash(grep:*), Bash(find:*)
argument-hint: "<ASVS id, Top 10 id or topic, e.g. 8.2.2, A01, API1, multi-tenant, CSRF>"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# /owasp-lookup

Answer "what does OWASP say" from the vendored copies, never from memory and
never from the web: the copies are the pinned versions the baseline cites
(`.claude/rules/auth-security.md`). Quote the text exactly; a paraphrase is
not a citation.

## Where to look

Find the OWASP trees first: `find docs/specs -maxdepth 3 -iname '*owasp*'`
or `-iname '*asvs*'`, and read their `PROVENANCE.md` for the pinned version.
If no OWASP tree is vendored yet, stop and say so: the row in
`docs/VERSIONS.md` and the vendoring script come first.

1. **An ASVS 5.0 id** (`<chapter>.<section>.<n>`, for example `8.2.2`): grep
   the chapter files for the id in bold (`\*\*8\.2\.2\*\*`), or the flat
   JSON export with `jq` when it is vendored, and read the section heading
   above it for context and its level.
2. **A topic:** grep the ASVS chapters and the cheat sheets case-insensitive
   for the topic words. The chapters: V1 encoding and sanitisation, V2
   validation and business logic, V3 web frontend, V4 API, V5 files, V6
   authentication, V7 sessions, V8 authorisation, V9 self-contained tokens,
   V10 OAuth and OIDC, V11 cryptography, V12 secure communication, V13
   configuration, V14 data protection, V15 secure coding and architecture,
   V16 logging and errors. For OpenCash the cheat sheets used most are
   Multi-Tenant Security, Authorization, Cryptographic Storage, Key
   Management, OAuth 2.0, Session Management, Logging and CSV Injection.
3. **A Top 10:2025 category** (`A01` to `A10`): read
   `docs/specs/owasp-top10/Top10/2025/docs/en/A<NN>_2025-*.md`. **An API
   Security Top 10 2023 risk** (`API1` to `API10`): read
   `docs/specs/owasp-top10/API-Security/editions/2023/en/0xa<N>-*.md`
   (`0xaa` is API10).

## What to return

- The verbatim text in a block quote, with its id (`ASVS 5.0 8.2.2`, level),
  its section heading, and its path and line.
- The most useful cheat-sheet section for it, quoted the same way.
- How it bears on OpenCash's standing decisions (tenant isolation, the
  admin boundary, e-mail-first sign-in by issuer or passkey, post-quantum), and every gap: a requirement
  that is ambiguous here or a topic no vendored document covers, as a
  question.

## Never

- Never quote OWASP from memory or a web page; if the vendored copy lacks
  it, say so.
- Never edit a file under `docs/specs/`.
