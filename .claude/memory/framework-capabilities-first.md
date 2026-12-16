---
name: framework-capabilities-first
description: Check the bundled Laravel for Rust docs and CHANGELOG.md for an existing feature before writing own code, and re-check on every framework upgrade (owner 2026-12-16)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash does everything the Laravel way: a feature the framework already
provides is used, never rebuilt (owner, 2026-12-16, with the 0.4 upgrade).

**Why:** own code duplicates what the framework maintains and tests, and
drifts from it on every release.

**How to apply:** before writing code, search the bundled docs and the
crate's `CHANGELOG.md`; own code stays only where the docs show the
framework does not reach. Every upgrade re-reads the changelog and the docs
index for features that replace our code, and files a Task per feature it
cannot adopt in the upgrade PR (`.claude/rules/laravel-rust.md`). Related:
[[laravel-rust-is-beta]], [[least-code]].
