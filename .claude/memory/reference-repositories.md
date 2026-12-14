---
name: reference-repositories
description: OpenCash is not a FerroHEALTH product but follows the same working conventions; the launcher, eduLIMS, FerroSYS and FerroEHR checkouts are read-only prior art
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash is an OpenHospi product, not part of the FerroHEALTH family. It
follows the same working conventions. These checkouts are read-only prior
art for process and tooling:

- `~/WebstormProjects/SMART-on-openEHR-launcher-v2`: the closest web-app
  template (rules, hooks, agents, skills).
- `~/WebstormProjects/eduLIMS`: requirements-as-draft, auth, database and
  integration rules, the lookup skills.
- `~/RustroverProjects/FerroSYS`, `~/RustroverProjects/FerroEHR`: Rust style
  and the family memories.

**Why:** owner instruction at the bootstrap, 2026-12-14.

**How to apply:** read them freely; never change them from here. Their
healthcare-specific rules (openEHR, SMART, EHDS) do not apply. A sibling's
behaviour is evidence, never the oracle.
