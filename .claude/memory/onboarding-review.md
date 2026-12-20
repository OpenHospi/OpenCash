---
name: onboarding-review
description: A new vereniging starts at once in a pending state; invitations, e-mail and integrations wait for a person of the OpenCash team (target 1 working day); a passing signed KvK extract only moves the application up the review queue; never an automatic rejection; one administration per KvK number; takeover by request only when no role holder is left (owner 2026-12-14, 2026-12-18)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

A new vereniging gets its administration at once in the `pending` state and
can set up and book. Everything that reaches third parties (invitations and
other e-mail beyond the bestuur roles, Mollie and the Congressus API) waits
until a person of the OpenCash team approves, from metadata only
([[admin-never-reads-ledger]]). The target is 1 working day. While pending, a
vereniging may invite its bestuur roles; there is no upload quota, only the
per-file limits (#558, #759). A signed KvK extract that passes the check
(#726) moves the application to the front of the review queue; it never
activates by itself, and an issuer sign-in gives no priority. A new bestuur
takes over by itself: the old penningmeester or a bestuurslid invites the
new one. Only when no role holder is left or answers does someone request a
takeover; every role holder gets a mail and 14 days to object, the request
needs a KvK extract naming the applicant as bestuurder, the team checks it
during those 14 days, and then invites the applicant as penningmeester
(#557, owner 2026-12-18). There is no issuer-group path and no DNS proof;
the OpenCash team never grants access on its own. Checks approve or route
to review, never reject; a rejection is a person's, with a reason and 30
days for export and objection. An objection is a reply to
support@opencash.nl that the stichting's bestuur decides with four eyes, as
a procedure, without a screen in OpenCash (#556, #759). One administration per KvK
number; a second claim goes to review. No invite codes, no captcha at launch.

There are two signup limits, both configuration values: 3 administrations
per IP address per 24 hours and 200 per day in total. At least two volunteers review, with a signed
confidentiality commitment, signing in with the stichting's Google Workspace,
which enforces a passkey second step (owner, 2026-12-15; #418, #520).

**Why:** owner decision, 2026-12-14, after research into the abuse risks
of a free signup (invitation spam, KvK squatting) and ASVS 5.0 2.4.1.

**How to apply:** `docs/ARCHITECTURE.md` 4.3 holds the states and the
flow; the server enforces the states. Related: [[kvk-check-provider]],
[[verenigingen-only]].
