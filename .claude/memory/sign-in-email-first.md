---
name: sign-in-email-first
description: Sign-in starts with the e-mail address only and routes to the vereniging's OIDC issuer (Congressus, Entra, Google, generic); without an issuer the user signs in with a passkey; no passwords, no magic-link login, no SAML (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Sign-in is identifier-first: one e-mail field, no row of provider buttons.
OpenCash routes a known user or a domain to the vereniging's configured OIDC
issuer (Congressus, Microsoft Entra, the vereniging's own Google Workspace
or any generic issuer); the vereniging registers that app itself. OpenCash
registers no platform-wide Google or Microsoft app. Without an issuer
the user signs in with a passkey (WebAuthn with user verification), which
is how the first penningmeester signs up: confirm the e-mail address by a
link, then create a passkey and receive recovery codes. Full-ledger roles
signing in through an issuer add a passkey or TOTP in OpenCash
([[tenant-key-model-option-b]] for the data side, issue #57).

There are no passwords, no SAML, and no sign-in by magic link or e-mail
code: OWASP ASVS 5.0 6.3.6 (level 3, which applies to sign-in here) forbids
e-mail as an authentication factor. An e-mail link only confirms an address
or delivers an invitation. TOTP alone is one factor and is never the only
sign-in. A computer without passkey support signs in with the phone as the
key (WebAuthn cross-device, a QR code) or a hardware security key; a lost
device is covered by recovery codes or a reset by another board member.

**Why:** owner decision, 2026-12-14: sign-in like claude.ai without
provider buttons, and the first penningmeester signs up before any issuer
exists; no platform-wide Google or Microsoft login, because that needs an
app registered and run by OpenCash.

**How to apply:** `.claude/rules/auth-security.md` and
`docs/ARCHITECTURE.md` 4.4. Never add a password form, a SAML library or
an e-mail login code.
