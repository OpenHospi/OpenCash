---
name: oidc-only-no-saml
description: Sign-in is OIDC only (Google, Microsoft Entra, any generic OIDC issuer), configured per tenant by the customer; no SAML (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Authentication is OpenID Connect only: Google, Microsoft Entra ID and any
generic OIDC issuer, configured per tenant (vereniging) by the customer.
There is no SAML and no local password sign-in in production.

**Why:** owner decision, 2026-12-14.

**How to apply:** `.claude/rules/auth-security.md`. Per-tenant provider
settings live in the database and are built on the framework's
`social::Driver` trait. Never add a SAML library or a password form.
