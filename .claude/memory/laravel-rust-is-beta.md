---
name: laravel-rust-is-beta
description: laravel-rust is 0.x beta: pin it, upgrade in its own PR with the bundled upgrade guide, report framework defects upstream; the risk for a financial product is an open owner question
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

`laravel-rust` is in beta (0.x): a minor release may break the API. Whether
beta status is acceptable for a financial product, and the plan for a
breaking change, is an open owner question (`docs/ARCHITECTURE.md`).

**Why:** the framework is young; a surprise upgrade could change behaviour
of money code.

**How to apply:** the version is pinned in `docs/VERSIONS.md` and
`Cargo.lock`; an upgrade is its own issue and PR through the
`upgrading-laravel-rust` skill, with the full gate green. A framework defect
is an `upstream-report` issue with a reproduction, never a patched registry
copy. Related: [[opencash-stack]].
