---
name: onboarding-review
description: A new vereniging starts at once in a pending state; invitations, e-mail and integrations wait for a person of the OpenCash team (target 1 working day); a passing KvK check plus Congressus sign-in only moves the application up the review queue; never an automatic rejection; one administration per KvK number (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A new vereniging gets its administration at once in the `pending` state and
can set up and book. Everything that reaches third parties (invitations and
other e-mail, Mollie and the Congressus API, the full upload quota) waits
until a person of the OpenCash team approves, from metadata only
([[admin-never-reads-ledger]]). The target is 1 working day. A passing KvK
check plus sign-in through the vereniging's Congressus issuer moves the
application to the front of the review queue; it never activates by itself,
because a Congressus sign-in does not prove the site belongs to the KvK
number (owner, 2026-12-15). A new board takes over an existing
administration through a current role holder, the issuer group mapped to
the board, a domain proof or a person comparing the KvK bestuurders; the
OpenCash team never grants access itself. Checks approve or route
to review, never reject; a rejection is a person's, with a reason, 30 days
for export and appeal, decided by a second admin. One administration per KvK
number; a second claim goes to review. No invite codes, no captcha at launch.

The limits are configuration values with the defaults of
`docs/ARCHITECTURE.md` 4.3 (per IP 3 administrations per 24 hours, 200 per
day in total). At least two volunteers review, with a signed
confidentiality commitment and a hardware security key; they see the
applicant's name only for a claim (owner, 2026-12-15).

**Why:** owner decision, 2026-12-14, after research into the abuse risks
of a free signup (invitation spam, KvK squatting) and ASVS 5.0 2.4.1.

**How to apply:** `docs/ARCHITECTURE.md` 4.3 holds the states and the
flow; the server enforces the states. Related: [[kvk-check-provider]],
[[verenigingen-only]].
