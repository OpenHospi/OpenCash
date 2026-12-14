---
name: rules-as-code
description: Rules of the Belastingdienst and other bodies are vendored and turned into generated Rust (rules as code), each rule with its source and validity period
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The rules of the Belastingdienst and other bodies (VAT rates and exemptions,
VPB rules for verenigingen, SBR and the Nederlandse
Taxonomie, reporting guidance) are vendored under `docs/specs/` and turned
into generated code. Each generated rule carries its source citation and
its validity period.

**Why:** owner decision, 2026-12-14: rules change per year and must be
traceable to their source.

**How to apply:** `.claude/rules/vendored-inputs.md` (Rules as code). Never
hand-edit generated output; change the data or the generator. Which sources
exactly is still being researched (`docs/ARCHITECTURE.md` 4.6).
