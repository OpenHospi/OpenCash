---
name: sign-in-email-first
description: Sign-in starts with the e-mail address and routes a verified domain to the vereniging's generic OIDC issuer (never to Congressus); an issuer is live only after one test sign-in; an account comes from an invitation, the synced Congressus member list or a proven domain's switch, with no per-vereniging link; otherwise a passkey; full-ledger roles add a passkey or security key, never TOTP; no passwords, magic links or SAML (owner 2026-12-14, 2026-12-15, 2026-12-19, 2026-12-20)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Sign-in is identifier-first: one e-mail field, no row of provider buttons.
OpenCash routes a domain the vereniging verified (DNS TXT) to its configured
OIDC issuer (Microsoft Entra, the vereniging's own Google Workspace or any
generic issuer); the vereniging registers that app itself. A Congressus
issuer has no domains and a verified domain never routes to it: every member
signs in with an own Congressus account at any address (owner, 2026-12-20,
#1261). A new or changed issuer is not listed under "Inloggen via je
vereniging" and its domains do not route until one sign-in or link through
it worked; the penningmeester's test from Instellingen, Inloggen does that
and links their own account (owner, 2026-12-20). OpenCash
registers no platform-wide Google or Microsoft app. Without an issuer
the user signs in with a passkey (WebAuthn with user verification), which
is how the first penningmeester signs up: confirm the e-mail address by a
link, then create a passkey and receive recovery codes. An account comes
from an invitation or from the member list (owner, 2026-12-19, #995): the
Congressus member sync makes a user without a role, and no mail, for each
member of the chosen statuses while "Leden mogen inloggen en declaraties
indienen" is on; that member signs in through the Congressus issuer, linked
by the member id, which is the `sub`, never by the e-mail address. Leaving
the statuses or switching it off ends that access; a role holder always
signs in, and a role is given apart from the list with one passkey
invitation. The penningmeester or a bestuurslid
invites a pasted list or CSV of addresses, one invitation without a role
each, within the vereniging's daily limit and refused whole when it does
not fit (owner, 2026-12-20). The list stays available whenever no domain
switch is on, whatever the issuer (owner, 2026-12-20, #1261). A proven domain has its own switch,
"Iedereen met een @domein-account mag declaraties indienen", off by
default (owner, 2026-12-19 and 2026-12-20): on, a generic issuer's account
at that domain gets a user without a role when the issuer vouches for the
address (`email_verified`, Google's `hd` equal to the domain, or Entra's
`xms_edov`); off, or the domain removed, ends those sessions. Otherwise a
sign-in at an issuer creates no account. The address lookup finds
gmail and university addresses too, so there is one sign-in screen and no
link per vereniging; nothing lives under `/v/`. The invitation offers the
vereniging's issuer next to the passkey, and that sign-in links the account
on `iss` plus `sub`. Full-ledger roles (penningmeester, bestuur, kascommissie,
aspirant-penningmeester) signing in through an issuer add a passkey or
a hardware security key in OpenCash, never TOTP (owner, 2026-12-15; ASVS
5.0 6.3.3 at level 3; issue #57). Synced passkeys count, under the
documented rationale and mitigating controls in `docs/ARCHITECTURE.md` 4.4
(owner, 2026-12-15).

There are no passwords, no SAML, and no sign-in by magic link or e-mail
code: OWASP ASVS 5.0 6.3.6 (level 3, which applies to sign-in here) forbids
e-mail as an authentication factor. An e-mail link only confirms an address
or delivers an invitation. TOTP is never the only sign-in and never the second factor
of a full-ledger role. A computer without passkey support signs in with the phone as the
key (WebAuthn cross-device, a QR code) or a hardware security key; a lost
device is covered by recovery codes or a new invitation from a board member.

**Why:** owner decision, 2026-12-14: sign-in like claude.ai without
provider buttons, and the first penningmeester signs up before any issuer
exists; no platform-wide Google or Microsoft login, because that needs an
app registered and run by OpenCash.

**How to apply:** `.claude/rules/auth-security.md` and
`docs/ARCHITECTURE.md` 4.4. Never add a password form, a SAML library or
an e-mail login code.
