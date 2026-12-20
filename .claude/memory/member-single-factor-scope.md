---
name: member-single-factor-scope
description: A member signed in with one factor (Congressus amr pwd) only submits and reads own declaraties; anything more needs a passkey or an issuer amr of mfa, hwk or swk; one account per vereniging (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

A member signed in with a single factor only submits and reads the own
declaraties. Everything that shows
another person's data or posting lines needs a passkey or an issuer `amr` of
`mfa`, `hwk` or `swk`. A new IBAN is a warning to the penningmeester, never
a step-up. An account belongs to one vereniging; someone in two has two accounts and
switches between them in the sidebar (owner, 2026-12-19; #812).

**Why:** owner, 2026-12-15. Congressus always sends `amr` `["pwd"]`; this is
a documented relaxation of ASVS 5.0 6.3.3 with mitigating controls.

**How to apply:** `docs/ARCHITECTURE.md` 4.4 and
`.claude/rules/auth-security.md`. Related: [[sign-in-email-first]],
[[integrations]].
