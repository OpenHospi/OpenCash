---
name: review-the-preview-yourself
description: The orchestrator looks at every changed preview page itself, in light and dark at desktop and phone width, before telling the owner it is ready; green tests and a worker's report are not a review (owner 2026-12-16)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Before the orchestrator tells the owner that a design or UI change is ready
to click through, it opens every changed page itself with Playwright, in
light and dark mode at desktop and phone width, and checks it against the
checklist: the page title and its actions on one line, only the content
scrolls, hover and destructive red visible, no clipped or overflowing
tables, one money format, kostenplaats numbers shown, little text.

**Why:** the owner found misplaced page actions, a scrolling header, a
missing destructive hover and an overflowing settings table on pages the
orchestrator had announced as ready on the strength of green tests and the
worker's report (owner, 2026-12-16).

**How to apply:** findings go back to the worker first; the owner hears
"ready" only after the orchestrator's own pass is clean. Screenshots stay in
the session scratchpad, never in the owner's folders.
