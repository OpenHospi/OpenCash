---
paths:
  - "src/**"
  - "database/**"
  - "tests/**"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Tenant isolation, the admin boundary and encryption

A tenant is one vereniging. Its bookkeeping is
its own. The owner's decision (2026-12-14): **the platform admin dashboard
shows metadata only and must never be able to read a tenant's bookkeeping.**
**Not zero-knowledge** (owner, 2026-12-14, option B of
`docs/research/tenant-data-protection.md`): per-vereniging AES-256 data keys,
wrapped by a self-hosted OpenBao on its own host. The app runtime may
unwrap them; the admin dashboard and operators hold no decrypt right.
The OpenCash team has no support access to a tenant's books (owner,
2026-12-15).

## Isolation inside the application

- **Every query on tenant data is scoped to the tenant of the session** in
  the same query (a join or a `WHERE tenant_id = …` from the session, never
  from the request), never fetched first and filtered after. An id from the
  client (an entry, an account, a kostenplaats, a document) is checked against
  the session's tenant in that query.
- **PostgreSQL row-level security is the second lock:** tenant tables carry
  a policy on `tenant_id` set from the connection's session setting, so a
  missed filter in the application still returns nothing.
- **Roles are the third:** the role in the vereniging decides each action,
  enforced by a policy (`#[policy]`) and the query, never by hiding a menu.
  Roles are checked per action, deny by default. A member without a role
  reaches only the own declaraties. No scope exists per kostenplaats.
- **Derived data leaks too:** totals, exports, search results, reports and
  notifications apply the same scope as the detail views.
- Every role-scoped handler has negative tests per role and per tenant
  (`testing.md`, the isolation level).

## The admin boundary

- **The admin dashboard is a separate role with its own database user.**
  That user has `SELECT` on metadata tables or views only (tenant
  usage counters, status, the audit of admin actions) and no privilege at
  all on ledger, document or key tables. The grant is in a migration and a
  test asserts it.
- **Admin code never decrypts tenant data** and holds no right on the key
  material. It reads no ledger table, through no view, export or backdoor.
- **No support access, no break-glass** (owner, 2026-12-15;
  `docs/ARCHITECTURE.md` 4.1). The OpenCash team has no path into a tenant's
  bookkeeping, not even temporary or with consent. For support the
  penningmeester shares their own screen. Never build an impersonation,
  "view as" or support-token feature.
- **A justice demand** is handled by the bestuur of the stichting
  (`docs/ARCHITECTURE.md` 4.14). Build nothing for it: no decrypt function, no
  register.

## Envelope encryption

- Each tenant has its own data-encryption keys, wrapped by a key-encryption
  key held in a key-management system the application role can use and the
  admin role cannot.
- Data at rest is encrypted with AES-256-GCM (`post-quantum.md`): a fresh
  nonce per encryption, never reused under one key, the tenant id and the
  record's identity bound as associated data so a ciphertext cannot move to
  another tenant or row.
- Key rotation re-wraps data keys without downtime; a decrypt failure fails
  closed and is logged without the ciphertext or the key.
- **What is encrypted** (owner, 2026-12-15; `docs/ARCHITECTURE.md` 4.1),
  under the tenant's keys: descriptions and memo text, counterparty names,
  IBANs, every person field, documents, and integration credentials (OIDC
  client secret, Congressus API key, Mollie tokens).
- **Blind indexes** exist only for exact match on IBAN, invoice number,
  member number and e-mail address (the e-mail index serves sign-in and
  uniqueness, #122).
- **What stays plaintext:** amounts (`bigint` cents, so the database checks
  that an entry balances, `reliability.md`), dates, the financial year,
  account and kostenplaats ids, status and the tenant id. A field on neither
  list is encrypted until `docs/ARCHITECTURE.md` names it.
- A plaintext amount is still ledger data: the admin role cannot read it,
  and it never goes to a log or to telemetry.
- Background jobs (Mollie webhooks, the daily Congressus sync) need to write tenant data
  while nobody is signed in; that is why the model is not zero-knowledge.
- **A queued job never carries decrypted tenant data.** Its payload holds
  ids and ciphertext only; it decrypts what it needs when it runs, inside
  the vereniging's scope (#149).
- **A deletion that runs by itself checks the hold per tenant first**
  (`docs/ARCHITECTURE.md` 4.14), in the same transaction that deletes. The
  exit deletion runs on schedule, deletes at most three tenant keys a day,
  and only through the definer functions of the schema owner (#760).
- No recovery key per vereniging exists.
- OpenBao unseals itself with a static key held only on its server, readable
  only by the `openbao` system user. That key never goes into a backup, a
  repository, a CI secret or the app's environment. Whoever has root on that
  server can reach the keys: a recorded deviation from ASVS 5.0 13.3.1 and
  13.3.3 at level 3. Until the pilot ends that server is the app's own, so
  no whole-server backup or snapshot is ever taken of it
  (`docs/ARCHITECTURE.md` 4.1).

## Never

- Never let admin or platform code select from a ledger table, call a
  decrypt function or read a tenant key.
- Never use one key for two tenants, or a static nonce.
- Never log or send to telemetry a decrypted value.
