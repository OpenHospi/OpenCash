---
name: official-specs-lead
description: The official sources (Dutch law, Belastingdienst, SBR, OWASP, IETF, OpenID, NIST, provider API docs, the bundled framework docs) lead every design; the architecture document only records
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A design starts from the official sources and maps the code onto them.
`docs/ARCHITECTURE.md` describes what is decided; where it adds what no
source asks for, or disagrees with one, the source wins and the document
changes.

**Why:** the owner across their repositories: products accumulate concepts no
specification needs, which is complexity.

**How to apply:** every design or review brief names the sources of
`.claude/rules/spec-adherence.md` as the authority. "No specification
governs this: our own design" is written only after the sources were
searched and named. Re-check a "cannot / blocked" claim before repeating it.
