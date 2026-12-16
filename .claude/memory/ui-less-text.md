---
name: ui-less-text
description: Less is more in the UI - no explanatory text a page works without; a title and the control are enough; a needed explanation goes behind a shadcn Tooltip or info icon; status and error messages stay short (owner 2026-12-16)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A page shows its title, its controls and at most one short line. No intro
sentences, no repeated hints, no paragraph that tells the user what the
button already says.

**Why:** the owner, 2026-12-16: generated UIs fill every page with
explanation, which makes them busy, confusing and hard to scan.

**How to apply:** before adding a sentence, remove it and see whether the page
still works. An explanation that is really needed goes behind a shadcn Tooltip
or a small info icon. Error and status messages stay, kept short. Related:
[[ui-shadcn-base-ui]], [[least-code]].
