---
paths:
  - "src/**"
  - "tests/**"
  - "resources/**"
  - ".env.example"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Authentication, authorisation and the OWASP baseline

## Sign-in: e-mail first, then the issuer or a passkey (owner, 2026-12-14)

- **Identifier-first.** The sign-in page asks only for the e-mail address.
  Only the address's domain routes: a domain a vereniging verified goes to
  that vereniging's OIDC issuer (Microsoft Entra ID, Google Workspace or
  any generic issuer; never Congressus, whose members sign in with their
  own accounts at any address), configured **per tenant by the customer**,
  once one sign-in through the issuer worked (owner, 2026-12-20, #1261). Every other address gets the same page, whether or not it has
  an account: "Inloggen met passkey" and "Inloggen via je vereniging", a
  search over the approved verenigingen with an issuer (ASVS 5.0 6.3.8;
  owner, 2026-12-19, #812). The issuer never follows from a personal
  address.
- **A routing domain is verified and exclusive.** A vereniging routes a
  domain only after it proves control with a DNS TXT record; never a public
  mail domain or one another vereniging verified (ASVS 5.0 6.8.1).
- **Without an issuer the user signs in with a passkey** (WebAuthn, user
  verification required). ASVS 5.0 V6.3 names device-bound passkeys as the
  hardware-based factor Level 3 asks for (6.3.3); a synced passkey is not
  device-bound, so the factor's strength follows the authenticator's
  attestation and backup flags.
  Sign-up confirms the e-mail address with a six-digit code (15 minutes,
  single use, bound to the signup session, 5 attempts; ASVS 5.0 6.6.2,
  6.6.3), then enrols the passkey and issues recovery codes; an invitation
  stays a signed link (owner, 2026-12-16). A full-ledger role that signs in
  through an issuer adds a passkey or a hardware security key in OpenCash,
  never TOTP (owner, 2026-12-15), unless the issuer's `amr` proves a
  phishing-resistant or multi-factor sign-in; otherwise the lowest strength
  is assumed (ASVS 5.0 6.8.4). A synced passkey counts (owner,
  2026-12-15), with the rationale and the mitigating controls ASVS 5.0
  6.3.3 asks for recorded in `docs/ARCHITECTURE.md` 4.4: user verification
  required, backup flags stored and shown, re-authentication and a
  notification for every factor change (7.5.1, 6.3.7), notification of
  suspicious sign-ins (6.3.5), revocable factors (6.5.6), short sessions
  (7.3.1, 7.3.2), and an option for the vereniging to require a hardware
  key.
- **A member signed in with a single factor** (Congressus always sends
  `amr` `["pwd"]`) submits and reads only the own declaraties. Everything that shows another person's
  data or posting lines needs a passkey, or an issuer `amr` of `mfa`, `hwk`
  or `swk` (RFC 8176; ASVS 5.0 6.8.4). This is a documented relaxation of
  ASVS 5.0 6.3.3 (owner, 2026-12-15) with the controls of
  `docs/ARCHITECTURE.md` 4.4: a "nieuw IBAN" warning to the
  penningmeester (no step-up), a mail to the member per declaratie, short
  sessions (7.3.1, 7.3.2), a submission rate limit (2.4.1), and the `amr`
  recorded per sign-in.
- **One account per vereniging** (owner, 2026-12-15). Someone in two
  verenigingen has two accounts; a switcher at the top of the sidebar
  offers the other accounts of the same address (owner, 2026-12-19, #812).
  A switch into a vereniging this session did not sign in to asks that
  account's own sign-in, its issuer or its passkey; the shared address never
  signs another account in (ASVS 5.0 6.8.1). The session stays in one
  vereniging, and the server re-derives tenant and membership on every
  request (ASVS 5.0 6.8.1, 8.4.1).
- **No passwords, no SAML, no e-mail sign-in.** A link or code sent by
  e-mail never authenticates (ASVS 5.0 6.3.6); it only confirms an address
  or carries an invitation. TOTP is never the only sign-in and never the
  second factor of a full-ledger role.
- **No platform-wide social login.** OpenCash registers no Google or
  Microsoft app of its own; Google and Entra are only a vereniging's own
  issuer, registered by the vereniging. A device without passkey support
  uses the phone as the key (WebAuthn hybrid transport, a QR code) or a
  hardware security key. Recovery is a recovery code plus an e-mailed code
  or the issuer sign-in (NIST SP 800-63B-4 §4.2.2.2, ASVS 5.0 6.4.4), or a
  board member revokes the account and invites the person again, with a
  notice to the rest of the bestuur; the OpenCash team never grants access (`docs/ARCHITECTURE.md` 4.4). A temporary local sign-in for
  development, if one exists, is off unless the environment is local and an
  explicit flag is set, and a test proves it is off in a production build.
- **Per-tenant configuration lives in the database,** not the environment:
  issuer URL (discovery), client id, client secret, allowed e-mail domains.
  The framework's social login registers providers at boot and reads their
  client id and secret from the environment, unless a login passes its own
  client with `social::provider(..).client(..)` (laravel-rust 0.4,
  `social-login.md`, "Dynamic client credentials"); its docs cover no
  `nonce` and no ID-token signature check.
  Whether the per-tenant client fits on `social::Driver` or needs its own
  OIDC client is decided in `docs/ARCHITECTURE.md` 4.4 before it is built;
  the checks below are ours either way.
- **Fixed security settings, never options:** the authorization code flow
  with PKCE S256, `state` and `nonce` checked, the ID token verified
  (signature against the issuer's JWKS, `iss`, `aud`, `exp`, `iat`,
  `nonce`), the `iss` response parameter checked where the provider sends
  it (RFC 9207), scopes `openid email profile`, plus `bank` for a
  Congressus issuer only while the IBAN-prefill setting is on (ASVS 5.0
  10.2.3). No implicit or password
  grant.
- **Account linking is never by e-mail alone.** A user is keyed by issuer
  plus `sub`. An e-mail match links nothing unless the tenant's domain
  allowlist admits the domain and the issuer marks the address verified;
  two issuers never take over each other's accounts.
- **Secrets at rest:** a tenant's OIDC client secret is encrypted
  (`tenant-isolation-and-encryption.md`), write-only in the UI, never in a
  response or a log.
- **SSRF:** an issuer or JWKS URL a customer enters is fetched only over
  https, never to a private, loopback, link-local or metadata address after
  DNS resolution, with a timeout and a size cap.
- **Sessions:** a new session id at sign-in, an `HttpOnly`, `Secure`,
  `SameSite=Lax` cookie, server-side invalidation at sign-out, an idle and an
  absolute timeout. No token in `localStorage`.

## Authorisation

- Checked on the server in every handler, before any data is read, with
  policies (`#[policy]`, the `auth-and-authorization` skill). A hidden button
  is UX, never the boundary.
- Roles are per tenant, one per user, as docs/ARCHITECTURE.md 4.5 records
  them: the penningmeester (books, imports bank statements, approves
  declaraties and sets their account, kostenplaats and subkostenplaats), the
  bestuur (every bestuurslid reads the whole ledger; the bestuur decides who
  else books), the kascommissie (appointed by the ALV, reads while
  appointed, changes nothing, never a bestuurslid), the
  aspirant-penningmeester (treasurer-elect: reads everything the
  penningmeester reads, changes nothing; owner, 2026-12-16). An advisory
  body gets no role of its own (owner, 2026-12-19). Every member may submit a declaratie and sees
  only the own declaraties. No role or access exists per kostenplaats; the
  "Is een commissie" flag only groups the display and is never an access
  check. Nobody grants more rights than they hold.
  The role model is draft: do not invent a role the requirements do not
  name; ask (`requirements-are-draft.md`).
- Deny by default; no role implies another unless the requirements say so.
- Tenant scope: `tenant-isolation-and-encryption.md`.

## The OWASP baseline

The baseline is OWASP ASVS 5.0 Level 2, with Level 3 for key management and
encryption, for authentication and sessions, and for the tenant and admin
boundary with its append-only audit log (owner, 2026-12-14; no hash chain
or anchor, owner, 2026-12-22). Read it from the vendored copy under
`docs/specs/` (`/owasp-lookup`), never from memory. Cite a requirement as
`ASVS 5.0 <chapter>.<section>.<n>` after reading its text. The Top 10:2025
(not vendored yet; cite owasp.org until it is) is the checklist:

- **A01 Broken Access Control:** tenant and role checked in the
  handler and the query; no IDOR; the admin role reads no ledger data.
- **A02 Security Misconfiguration:** security headers (CSP, HSTS,
  `X-Content-Type-Options`, `frame-ancestors`), no debug output in
  production, no default credentials.
- **A03 Software Supply Chain Failures:** exact pins, lockfiles,
  cargo-deny, `npm audit`, pinned action SHAs (`ci-cd.md`).
- **A04 Cryptographic Failures:** `post-quantum.md`.
- **A05 Injection:** bound parameters only, React escaping, no
  `dangerouslySetInnerHTML`, CSV and export cells neutralised against
  formula injection.
- **A06 Insecure Design:** posted entries immutable, no support access
  to a tenant's books, webhooks verified by fetching from the provider.
- **A07 Authentication Failures:** the issuer and passkey sign-in as above,
  no e-mail login, a second factor for full-ledger roles.
- **A08 Software or Data Integrity Failures:** CSRF protection on every
  state-changing request (`csrf.md` in the bundled docs); signed audit log;
  uploads parsed, never executed.
- **A09 Security Logging and Alerting Failures:** failed sign-ins, refused
  authorisation and admin actions logged, without personal
  or ledger data.
- **A10 Mishandling of Exceptional Conditions:** fail closed; no stack trace
  or SQL in a response.

## Personal data (AVG/GDPR)

- No real personal or financial data in code, fixtures, seeds, logs,
  screenshots, issues or PRs. The repository and tracker are public.
- Data minimisation: OpenCash stores what bookkeeping and the law need;
  member data from Congressus is limited to what a booking needs.
- Logs carry ids, never names, e-mail addresses, IBANs or amounts tied to a
  person.
