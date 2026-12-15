---
name: file-upstream-reports
description: Defects, contradictions and silences in a published source or in Laravel for Rust are drafted for the upstream's own tracker after an independent re-check; posting is the owner's call
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

An `upstream-report` issue records a defect, contradiction or silence in a
published source (a law text, a Belastingdienst publication, an API
reference) or in the Laravel for Rust framework and its shipped skills. It
is re-checked against the current upstream text, de-duplicated against the
upstream's open issues, and drafted for the upstream's own tracker.

A trivial slip in someone else's documentation that does not affect OpenCash
(a wrong version number in one line) gets no issue (owner, 2026-12-15).

**Why:** the owner wants to contribute back; a report kept in our tracker
never reaches the people who can fix it.

**How to apply:** workers draft; posting under the owner's account is the
owner's call each time. No AI attribution, no internal names. Known first
candidate: the scaffold's `database-and-models` skill still writes
`AnyTransaction`, which laravel-rust 0.3 renamed to `Transaction`.
