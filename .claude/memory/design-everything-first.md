---
name: design-everything-first
description: Design and decide the whole product (every screen, role view, setting and flow of every milestone) before building, so the core never needs a refactor for a later feature; milestones set only the build order (owner 2026-12-16)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The whole product is designed and its open questions decided now, across
v0.1.0, v0.2.0 and v0.3.0. A milestone says when a screen is built, never
whether it is designed. Screens are reviewed as real pages on the shadcn
components (base-vega) with synthetic data before they are wired to data.

**Why:** the owner, 2026-12-16: a core built without the later features in
view leads to a major refactor later, which is worse than designing it all
first.

**How to apply:** a design or preview shows no "later" or "pilot" label; every
screen of every milestone is in it. A schema, route or component in the core
is checked against the later screens that will use it. Related:
[[no-vague-later]], [[core-then-pilot]], [[ui-shadcn-base-ui]],
[[ui-less-text]].
