---
name: official-cli-tooling-first
description: Use the official CLI for every artefact a tool manages (laravel make:migration, laravel make:*, cargo add, npm install, gh) instead of doing it by hand
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Before creating an artefact a tool manages, use its official CLI:
`laravel make:migration` for migrations, `laravel make:*` for the other
generators, `cargo add` and `npm install <pkg>@<version>` for dependencies,
`gh` for GitHub.

**Why:** the owner values the official path itself: it keeps conventions
right as tools evolve.

**How to apply:** say which CLI you used. Never hand-name a migration file.
