---
name: verwerkersovereenkomst-and-processors
description: Own verwerkersovereenkomst in docs/legal/, modelled on Decision (EU) 2021/915, Dutch binding, no lawyer for now; two bestuursleden accept with a register check; legitimate interest for signups and accounts; sub-processors Hetzner, Google Workspace and Sentry, accounts in the stichting's name; 14 days notice of our own new sub-processor (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Stichting OpenHospi is processor for a vereniging's bookkeeping and
controller for signups, accounts and security logs. The verwerkersovereenkomst
is an own text modelled on Decision (EU) 2021/915, Dutch binding, in
`docs/legal/verwerkersovereenkomst.md`; the team signs
`docs/legal/geheimhoudingsverklaring.md`. No lawyer for now (owner,
2026-12-15): the answers on #118 come from the legal texts. Only
verenigingen established in the Netherlands. Sub-processors: Hetzner Online GmbH with Hetzner Finland Oy,
Google Workspace for mail over its SMTP relay (no EU data region, accepted
by the owner; #109) and Sentry (AI features off, short
retention), all three accounts in the name of Stichting OpenHospi.
Mollie is its own controller and Congressus the vereniging's
processor. Terms: 14 days notice of a new sub-processor of OpenCash itself, while a
sub-processor's own new subcontractor is passed on as soon as OpenCash hears
(Hetzner DPA §7 lid 3 and 4 may shorten its 14 days), breach notice
within 24 hours, data-subject requests forwarded within 5 working days, a
yearly security summary, audits at no charge from OpenCash, acceptance and
re-acceptance by two bestuursleden checked once against the handelsregister
with a confirmation mail. The stichting's own basis for signups, accounts,
review and security logs is legitimate interest (AVG art. 6 lid 1 onder f).

**Why:** owner, 2026-12-15. The standard clauses cannot be used unchanged:
clause 7.7 e) needs a third-party beneficiary right Hetzner does not sign.

**How to apply:** `docs/ARCHITECTURE.md` 4.13. A new service that receives
tenant personal data is a sub-processor and an owner decision. Related:
[[retention-and-exit]], [[observability-sentry-eu]].

The accounts at Hetzner, Google and Sentry are in the name of Stichting
OpenHospi, and the stichting concluded each processing agreement (owner,
2026-12-15).
