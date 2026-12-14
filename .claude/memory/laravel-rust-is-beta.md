---
name: laravel-rust-is-beta
description: laravel-rust is 0.x beta: pin it, upgrade in its own PR with the bundled upgrade guide, report framework defects upstream; accepted by the owner with no extra rules (2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

`laravel-rust` is in beta (0.x): a minor release may break the API. The owner
accepts the beta for OpenCash, with no rules beyond the ordinary ones for a
dependency (owner, 2026-12-14).

**Why:** the framework is young; a surprise upgrade could change behaviour
of money code.

**How to apply:** the version is pinned in `docs/VERSIONS.md` and
`Cargo.lock`; an upgrade is its own issue and PR through the
`upgrading-laravel-rust` skill, with the full gate green. A framework defect
is an `upstream-report` issue with a reproduction, never a patched registry
copy. Related: [[opencash-stack]].
