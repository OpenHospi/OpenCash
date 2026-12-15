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
wrapped by a self-hosted OpenBao on its own host. The app runtime may
unwrap them; the admin dashboard and operators hold no decrypt right.
Break-glass needs signed consent of the bestuur, is time-boxed and scoped,
and is visible to the vereniging.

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
- **Break-glass support access** (owner, 2026-12-15; `docs/ARCHITECTURE.md`
  4.1) needs the consent of two bestuursleden. One is enough only for one
  document, one commissie or one boekjaar, and only when the bestuur
  recorded that its statuten let one bestuurder act alone (BW 2:45 lid 2);
  the whole ledger always takes two (ASVS 5.0 2.3.5). With a single
  bestuurslid: one approval plus a 24-hour wait and a notice to the role
  address. Each approval is a fresh passkey assertion with user
  verification over the hash of the consent record (ASVS 5.0 7.5.3); the
  broker's receipt is ML-DSA. Access is read-only, lasts at most 72 hours,
  can be revoked by any bestuurslid, notifies the bestuur and the
  kascommissie, and shows in an access log in the vereniging's settings. No
  standing support access, and no consent assumed.
- **A justice demand** is handled by the stichting's legal contact
  (`docs/ARCHITECTURE.md` 4.14), never by support or admin code. The
  technical route for an order that compels decryption is not designed;
  build none.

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
- **Blind indexes** exist only for exact match on IBAN, invoice number and
  member number.
- **What stays plaintext:** amounts (`bigint` cents, so the database checks
  that an entry balances, `reliability.md`), dates, the financial year,
  account and commissie ids, status and the tenant id. A field on neither
  list is encrypted until `docs/ARCHITECTURE.md` names it.
- A plaintext amount is still ledger data: the admin role cannot read it,
  and it never goes to a log or to telemetry.
- Background jobs (Mollie webhooks, the daily Congressus sync) need to write tenant data
  while nobody is signed in; that is why the model is not zero-knowledge.
- **A legal hold** on a tenant blocks every deletion of its data and the
  destruction of its key (`docs/ARCHITECTURE.md` 4.11).
- No recovery key per vereniging exists. How OpenBao is
  unsealed, and the HSM route, are open (#96): never decide them in code.

## Never

- Never let admin or platform code select from a ledger table, call a
  decrypt function or read a tenant key.
- Never use one key for two tenants, or a static nonce.
- Never log or send to telemetry a decrypted value.
