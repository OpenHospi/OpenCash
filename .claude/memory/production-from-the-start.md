---
name: production-from-the-start
description: OpenCash is never a proof of concept; every design is built as for production now, and "nothing is stored yet" or "few verenigingen will hit this" never justifies a shortcut (owner 2026-12-18)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

OpenCash is built professionally from the first version. Every release is built for real verenigingen, never as a proof of concept. A design that only works because no data exists yet, because a vereniging keeps its old package next to it, or because "few verenigingen will hit this", is a shortcut that forces a major refactor or rewrite later, which the owner rates as worse.

**Why:** the owner reopened two choices made on that ground: an accepted edge case in the bank line keys (#564, "no real statements are stored yet") and the decision not to build a switch in the middle of a boekjaar (#107 point 3, "the old package runs in parallel"), now #599.

**How to apply:** never use "no data yet" or "only a few users" as a reason to leave a case unhandled or a feature out. Handle the edge case, or let a person decide it in the UI ([[people-decide-opencash-reminds]]). When advising the owner, name the production-grade option first. See [[design-everything-first]], [[no-half-solutions]] and [[core-then-live]].
