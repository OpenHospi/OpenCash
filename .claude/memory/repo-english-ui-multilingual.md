---
name: repo-english-ui-multilingual
description: Repository text is English; the UI and landing page are Dutch and English, no German planned, Dutch by default, each user picks; the owner writes Dutch and English mixed (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Code, identifiers, comments, docs, rules, memory, commits, PRs and issues
are English, as in the reference repositories. The user-facing UI and the
landing page are available in Dutch and English. German is not planned; it comes
when a vereniging asks for it (owner, 2026-12-15). The owner writes a mix of
Dutch and English.

**Why:** owner, 2026-12-14: "the UI should be English and Dutch and maybe
German in the future"; on 2026-12-15 German was dropped from the
plan. This replaces an earlier note that the UI was Dutch only.

**How to apply:** every user-facing string goes through translation from the
first screen; no hard-coded copy in a component or handler. Adding a language
is adding its translation files, never a code change per screen. Dutch is the
default, and every user picks their own language (owner, 2026-12-14); a
vereniging does not set one for all its members. Rules: `.claude/rules/writing-style.md`
(Languages) and `.claude/rules/inertia-react-ui.md` (Language and copy).
Answer the owner in Dutch in chat ([[respond-in-dutch]]); quote Dutch
sources verbatim.
