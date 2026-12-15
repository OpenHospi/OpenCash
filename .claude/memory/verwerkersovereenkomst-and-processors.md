---
name: verwerkersovereenkomst-and-processors
description: Own verwerkersovereenkomst modelled on Decision (EU) 2021/915, Dutch binding; sub-processors Hetzner, Google Workspace (SMTP relay, #109) and Sentry; Mollie and Congressus are none; breach notice in 24 hours, 14 days notice of a new sub-processor (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Stichting OpenHospi is processor for a vereniging's bookkeeping and
controller for signups, accounts and security logs. The verwerkersovereenkomst
is an own text modelled on Decision (EU) 2021/915, Dutch binding, with a
lawyer review. Sub-processors: Hetzner Online GmbH with Hetzner Finland Oy,
Google Workspace for mail over its SMTP relay (no EU data region, accepted
by the owner; #109) and Sentry (AI features off, short
retention). Mollie is its own controller and Congressus the vereniging's
processor. Terms: 14 days notice of a new sub-processor, breach notice
within 24 hours, data-subject requests forwarded within 5 working days, a
yearly security summary, re-acceptance of every new version in the app by
an authorised bestuurslid.

**Why:** owner, 2026-12-15. The standard clauses cannot be used unchanged:
clause 7.7 e) needs a third-party beneficiary right Hetzner does not sign.

**How to apply:** `docs/ARCHITECTURE.md` 4.13. A new service that receives
tenant personal data is a sub-processor and an owner decision. Related:
[[retention-and-exit]], [[observability-sentry-eu]].
