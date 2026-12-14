---
name: no-compat-shims
description: Refactors break internal APIs freely and leave nothing of the old shape: no deprecated aliases, shims, stubs or legacy modules; a removal aid lives one release only
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A refactor changes internal APIs as far as it needs to and leaves no trace
of the old shape: no `#[deprecated]` item, no alias or re-export for old
callers, no shim, wrapper, stub or `todo!()`, no legacy module. Every caller
moves in the same pull request. A removal aid (a named refusal of a removed
config key, environment variable or route) lives for exactly one release
and is then deleted.

**Why:** the owner across their repositories: "we should never support
legacy".

**How to apply:** published data stays readable: shipped migrations are
append-only, posted entries are immutable, and the audit trail is kept for
the retention period. Those are data, not code shapes, and never "cleaned
up". Related: [[new-design-no-legacy]].
