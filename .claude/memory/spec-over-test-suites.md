---
name: spec-over-test-suites
description: External test suites and sample files are regression signals, never the oracle; the governing source decides
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A third-party test set (a provider's sandbox fixtures, a taxonomy's sample
instances, another package's output) is a signal, never the oracle. A
failing case is judged against the governing source; if the suite is wrong,
keep the source's behaviour and record the case with its citation.

**Why:** chasing a pass rate encodes another party's mistakes.

**How to apply:** phrase a suite in every brief as "no regression without a
source-cited reason".
