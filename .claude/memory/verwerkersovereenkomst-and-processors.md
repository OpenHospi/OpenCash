---
name: verwerkersovereenkomst-and-processors
description: Own verwerkersovereenkomst in docs/legal/, modelled on Decision (EU) 2021/915, Dutch only, no lawyer for now; one bestuurslid accepts with an authority declaration; sub-processors Hetzner, Google Workspace and Sentry, accounts in the stichting's name; no liability cap, a new version applies 30 days after the mail with a free exit, restrict to read and export on misuse, no named court (owner 2026-12-15, 2026-12-18)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Stichting OpenHospi is processor for a vereniging's bookkeeping, its
users' accounts, the invitations and the mail to users (#606), and
controller for signups, security logs, error reports and mail about signups
and help. The verwerkersovereenkomst
is an own text modelled on Decision (EU) 2021/915, in Dutch only, in
`docs/legal/verwerkersovereenkomst.md`; the team signs
`docs/legal/geheimhoudingsverklaring.md`. No lawyer for now (owner,
2026-12-15): the answers on #118 come from the legal texts. Only
verenigingen established in the Netherlands. Sub-processors: Hetzner Online GmbH (Falkenstein and Nuremberg),
Google Workspace for mail over its SMTP relay (no EU data region, accepted
by the owner; #109) and Sentry (AI features off, short
retention), all three accounts in the name of Stichting OpenHospi.
Mollie is its own controller and Congressus the vereniging's
processor. Terms: 14 days notice of a new sub-processor of OpenCash itself, while a
sub-processor's own new subcontractor is passed on as soon as OpenCash hears
(Hetzner DPA §7 lid 3 and 4 may shorten its 14 days), breach notice
within 24 hours, data-subject requests forwarded within 5 working days, no
yearly security summary; audits start with documentation and written
answers, an inspection only when that is not enough or after a breach (AVG
art. 28 lid 3 onder h), at no charge from OpenCash; one bestuurslid accepts
the agreement and the gebruiksvoorwaarden at signup with name, function and
"ik ben bevoegd de vereniging hierin te vertegenwoordigen" (BW 2:45, 3:61
lid 2), with a confirmation mail to that person and the rol-adres; no
second acceptance and no handelsregister check by the team (#759). The stichting's own basis for signups, accounts,
review and security logs is legitimate interest (AVG art. 6 lid 1 onder f).

Owner choices of 2026-12-18 (#742): no liability cap (artikel 20 lid 1); a
new version of the agreement or the gebruiksvoorwaarden applies by itself
30 days after it is mailed to the bestuur and the rol-adres with what
changed and why, without re-acceptance; a vereniging that disagrees leaves
before that date, and an objection by mail keeps the old text until it has
left; a change the law requires or one only in the vereniging's favour may
apply sooner (artikel 19; BW 6:233 onder a); on misuse such as spam the
stichting may restrict the service at once to reading and exporting and
says why directly (artikel 15 lid 8, built in #745); after 24
months without a role holder's sign-in, one notice and the integrations
stop, with no read-only state (#759); exit deletion runs by itself unless a
hold is set; no parallel bookkeeping required (artikel 6 lid 4
advises a monthly export); no named court,
only Dutch law (artikel 20 lid 2). The Google and Sentry terms impose in
substance the same obligations (AVG art. 28 lid 4, EDPB 07/2020 para. 160;
compared in `docs/specs/processor-terms/PROVENANCE.md` and #742). Version
1.0 was adopted by the stichting's bestuur on 2026-12-19; the redaction of a
posted item (#744), the automatic exit deletion (#759), the team notice (#743)
and the breach procedure (`docs/legal/procedure-datalekken.md`, #747) exist.

**Why:** owner, 2026-12-15. The standard clauses cannot be used unchanged:
clause 7.7 e) needs a third-party beneficiary right Hetzner does not sign.

**How to apply:** `docs/ARCHITECTURE.md` 4.13. A new service that receives
tenant personal data is a sub-processor and an owner decision. Related:
[[retention-and-exit]], [[observability-sentry-eu]].

The accounts at Hetzner, Google and Sentry are in the name of Stichting
OpenHospi, and the stichting concluded each processing agreement (owner,
2026-12-15).
