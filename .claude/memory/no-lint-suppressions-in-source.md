---
name: no-lint-suppressions-in-source
description: Never silence a lint with #[allow] or #[expect] in production code; fix the code; suppressions are for test files only, with a reason
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A lint finding is solved, not silenced. `#[allow(...)]` and `#[expect(...)]`
do not appear in production code. A test file may carry one with a reason.
The same holds for a `vp check` suppression in TypeScript.

**Why:** the owner across their repositories: a suppression records that
nobody dealt with the finding.

**How to apply:** rewrite the code. The one exception is a lint firing
entirely inside a third-party macro expansion; say so out loud with the
reason when adding one.
