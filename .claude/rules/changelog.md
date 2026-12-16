---
paths:
  - "CHANGELOG.md"
  - "changelog.d/**"
  - "SECURITY.md"
  - ".github/workflows/release*.yml"
  - "scripts/release/**"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Changelog discipline (Keep a Changelog 1.1.0)

`CHANGELOG.md` is the release record (<https://keepachangelog.com/en/1.1.0/>
with SemVer <https://semver.org/spec/v2.0.0.html>), and the GitHub release
notes are cut from it. Nobody edits `CHANGELOG.md` in a feature PR. A change
with a user-visible effect adds a **fragment** under `changelog.d/`, and the
release cut assembles the fragments into the new version's section.

## Fragments

- **Name:** `changelog.d/<issue>-<kebab-slug>.<section>.md`, for example
  `changelog.d/42-kostenplaats-budgets.added.md`.
- **Section:** one of `added`, `changed`, `deprecated`, `removed`, `fixed`,
  `security`.
- **Content:** one or two sentences in English for the people who use or
  run OpenCash (a penningmeester, the operator): what changed for them, and
  the upgrade step when something breaks. Name the rule or law when the
  change implements or corrects one ("VAT returns for 2027 use the rates of
  the Wet OB 1968 as of 1 January 2027.").
- **A change in a computed figure is user-visible:** a rounding change, a
  new tax rule, a corrected budget calculation gets a fragment.
- **No user-visible effect** (a refactor, a test, CI, the `.claude/` setup):
  the PR carries `no-changelog` instead.

## Security entries

A `security` fragment names its advisory (a `GHSA-…` id, or the CVE of a
dependency). Never write exploit details before the advisory is published.

## Never

- Never edit a released section of `CHANGELOG.md`; correct it in the next
  release.
- Never add AI or Claude attribution to a fragment or a release note.
