---
name: least-code
description: As little code as possible that does as much as possible: no stubs, no functions that only wrap another, no legacy support, let PostgreSQL, the framework and the browser do the work (owner 2026-12-15)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Write the smallest amount of code that does the whole job. Never a stub, a
function that only calls another function, or a path that keeps an old shape
alive.

**Why:** the owner, 2026-12-15: every line makes maintenance harder and can
make the application slower.

**How to apply:**

- Use what is there first: a PostgreSQL constraint, a framework feature, a
  native HTML element. Then a maintained library. Own code comes last.
- Add a trait, a generic, a setting or a shared component when the second
  user of it exists.
- Read the finished diff once with the question "what can go", and delete it.
- Fewer lines never means less checking: the tests and the refusals that
  protect money and tenant isolation stay. Related: [[no-compat-shims]],
  [[efficiency-first-rust]], [[core-then-pilot]].
