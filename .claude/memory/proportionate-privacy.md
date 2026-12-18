---
name: proportionate-privacy
description: Privacy and security measures follow what the law requires and what good software commonly does; never degrade the product for every vereniging to solve a case of a few (owner 2026-12-18)
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

A privacy or security measure is proportionate: it follows what the governing source requires and what well-run comparable software does. When a risk concerns only some verenigingen (for example those flagged under AVG art. 9), the measure applies to them, not to everyone.

**Why:** the owner, 2026-12-18, reviewing PR #649, which stripped the vereniging, the description and the amount from every e-mail for all verenigingen because of the art. 9 case. That made mails useless and phishing-like and was not required by law. #644 (no nginx access log at all) and the invitation block of #639 went too far for the same reason; all three were reversed (#661, #662, #663).

**How to apply:** before deciding a privacy or security measure, name the source that requires it and how comparable products handle it; scope it to the cases that carry the risk; prefer a reminder over a block ([[people-decide-opencash-reminds]]). Name the usability cost in the decision. See [[production-from-the-start]] and [[least-code]].
