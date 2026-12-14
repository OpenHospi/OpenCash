---
paths:
  - "src/**"
  - "database/**"
  - "tests/**"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Tenant isolation, the admin boundary and encryption

A tenant is one vereniging. Its bookkeeping is
its own. The owner's decision (2026-12-14): **the platform admin dashboard
shows metadata only and must never be able to read a tenant's bookkeeping.**
**Not zero-knowledge** (owner, 2026-12-14, option B of
`docs/research/tenant-data-protection.md`): per-vereniging AES-256 data keys,
wrapped by a self-hosted OpenBao on separate hosts. The app runtime may
unwrap them; the admin dashboard and operators hold no decrypt right.
Break-glass needs consent signed by a board member (passkey), is time-boxed
and scoped, and is visible to the vereniging.

## Isolation inside the application

- **Every query on tenant data is scoped to the tenant of the session** in
  the same query (a join or a `WHERE tenant_id = …` from the session, never
  from the request), never fetched first and filtered after. An id from the
  client (an entry, an account, a commissie, a document) is checked against
  the session's tenant in that query.
- **PostgreSQL row-level security is the second lock:** tenant tables carry
  a policy on `tenant_id` set from the connection's session setting, so a
  missed filter in the application still returns nothing.
- **Commissie scope is the third:** a commissie-penningmeester reads only
  the budgets and posting lines of the commissies they hold a role in, and
  posts nothing,
  enforced by a policy (`#[policy]`) and the query, never by hiding a menu.
  Roles are checked per action, deny by default.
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
- **Break-glass support access** exists only as: an explicit, time-limited
  consent a board member of the vereniging signs in the app, a logged record of who accessed
  what and when, visible to the customer, and an automatic expiry. No
  standing support access, and no consent assumed.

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
- Which columns are encrypted, which stay searchable (and how), and where
  the KMS runs are design decisions recorded in `docs/ARCHITECTURE.md` with
  the owner; until then, assume ledger amounts, descriptions, counterparties,
  IBANs, documents and personal data are encrypted.
- Background jobs (Mollie webhooks, the daily Congressus sync) need to write tenant data
  while nobody is signed in; that is why the model is not zero-knowledge.
  The follow-up choices (key custodians, Shamir or HSM, the encrypted field
  list, break-glass rules, data on exit) are open owner questions: never
  decide them in code.

## Never

- Never let admin or platform code select from a ledger table, call a
  decrypt function or read a tenant key.
- Never use one key for two tenants, or a static nonce.
- Never log or send to telemetry a decrypted value.
