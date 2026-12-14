---
name: integrations
description: Integrations: Mollie (payments), Congressus (member administration), the bank through PSD2 via an aggregator not yet chosen (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash integrates with Mollie (the vereniging's own contribution and
ticket payments, booked automatically; Mollie Connect per tenant; never
billing of OpenCash customers, [[free-forever-donations]]), Congressus (Dutch member
administration: members and contributions) and the bank through PSD2. For
PSD2 an aggregator is used rather than an own AISP licence; which aggregator
is still to be compared. Consent expires periodically, so a re-consent flow
is needed.

**Why:** owner decision, 2026-12-14.

**How to apply:** each API is vendored and pinned before it is built against
([[rules-as-code]], `.claude/rules/vendored-inputs.md`); webhooks are
idempotent and verified by fetching from the provider
(`.claude/rules/reliability.md`). Never pick the PSD2 aggregator without the
owner. Related: [[kvk-check-provider]].
