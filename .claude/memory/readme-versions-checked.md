---
name: readme-versions-checked
description: The README's version badges and stack table must match the pinned versions; scripts/checks/readme-versions.sh fails CI on a stale minor, so a bump updates the README in the same PR
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The README shows Rust, Node.js, Laravel for Rust, Inertia, React, TypeScript,
Tailwind CSS, Vite Plus and PostgreSQL versions in its badges and stack
table. `scripts/checks/readme-versions.sh` compares them at major.minor with
`rust-toolchain.toml`, `.node-version`, `Cargo.lock`, `package-lock.json`
and the CI PostgreSQL image.

**Why:** the owner found the README showing TypeScript 5.9 and Vite Plus 1.8
while 7.0 and 1.9 were installed (2026-12-14), and wants every version kept
properly updated.

**How to apply:** every change that bumps a minor or major version (a
Dependabot pull request included) updates the README in the same pull
request; check the registry for newer releases when touching the stack, and
take any release published at least a day earlier. See
[[verify-versions-live]] and [[toolchain-newest-stable]].
