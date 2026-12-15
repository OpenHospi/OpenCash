---
name: tests-apart-from-code
description: Rust tests live in tests/it/<topic>.rs, one test binary per crate; only a private rule gets src/<module>/tests.rs behind one line, #[cfg(test)] mod tests; never a test body between the code (owner 2026-12-15)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Rust tests live in `tests/it/<topic>.rs`, and `#[laravel::test]` always does.
A private rule the public API cannot reach gets `src/<module>/tests.rs`, with
only `#[cfg(test)] mod tests;` in the source.

**Why:** the owner, 2026-12-15: the source stays clean. The Rust book puts
unit tests inside the source file because only they see private items; a
separate file keeps that access without the clutter.

**How to apply:** `.claude/rules/testing.md`. Start in `tests/it/`, and never
make an item `pub` only for a test. Related: [[least-code]].
