---
name: next-milestone-always
description: Keep a next milestone open, with a due date, after the active one so work that cannot finish in time has a home
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The repository keeps at least one open milestone after the active one, with
a due date.

**Why:** work that cannot finish in the active milestone needs a home that
is not "no milestone".

**How to apply:** when only the active milestone exists, create the next
`vX.Y.Z` with a due date. Move a straggler there with a comment saying why.
