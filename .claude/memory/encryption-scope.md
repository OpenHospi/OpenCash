---
name: encryption-scope
description: Encrypted per tenant - text, names, IBANs, person fields, documents, credentials; blind indexes only on IBAN, invoice number, member number and e-mail address; amounts stay plaintext bigint cents so the database checks the balance (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Encrypted under the tenant's keys: descriptions and memo text, counterparty
names, IBANs, every person field, documents, and integration credentials
(OIDC client secret, Congressus API key, Mollie tokens). Blind indexes exist
only for exact match on IBAN, invoice number, member number and the e-mail
address (sign-in and uniqueness per vereniging, #122). Plaintext:
amounts (`bigint` cents), dates, financial year, account and kostenplaats ids,
status, tenant id.

**Why:** owner, 2026-12-15. The database must check that an entry balances,
which it cannot do on ciphertext.

**How to apply:** `.claude/rules/tenant-isolation-and-encryption.md` and
`docs/ARCHITECTURE.md` 4.1. A field on neither list is encrypted until the
architecture names it. A plaintext amount is still ledger data: no admin
grant, no telemetry, and it stays readable in a backup until that ages out.
Related: [[tenant-key-model-option-b]], [[admin-never-reads-ledger]].
