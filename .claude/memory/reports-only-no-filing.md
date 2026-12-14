---
name: reports-only-no-filing
description: OpenCash only reports figures and overviews for BTW, VPB and the jaarrekening; it never files aangiftes with the Belastingdienst, so no Digipoort or SBR filing integration (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash produces the figures and overviews a vereniging needs for its BTW
and VPB returns and its jaarrekening. It never files an aangifte with the
Belastingdienst: there is no Digipoort connection and no SBR filing
integration.

**Why:** owner decision, 2026-12-14 (answers open question 4 of
`docs/ARCHITECTURE.md`).

**How to apply:** never build a filing client, a Digipoort certificate flow
or a submission status. SBR and the Nederlandse Taxonomie may still be read
as sources for what a report must contain ([[rules-as-code]]). Related:
[[free-forever-donations]].
