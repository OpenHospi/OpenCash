---
name: integrations
description: Integrations: Mollie (the vereniging's own payments), Congressus (members, contributie invoices and SEPA direct debit, which Congressus produces), bank statements by manual upload first and PSD2 later (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash integrates with Mollie (the vereniging's own contribution and
ticket payments, booked automatically; Mollie Connect per tenant; never
billing of OpenCash customers, [[free-forever-donations]]), Congressus and the
bank.

Congressus holds the members, the contributie invoices and the SEPA
direct-debit mandates, and produces the direct-debit batch file the
vereniging uploads to its bank itself (Congressus API v3.0 `SDDMandate`,
`SaleInvoice.use_direct_debit`, `BankMutation.is_sdd`; Congressus support
"Incasseren van facturen"). OpenCash never produces a SEPA direct-debit file:
it reads the collected batch and any storno from the bank statement and
matches them to the Congressus invoices.

Bank data arrives by manual statement upload first ([[bank-manual-upload-first]]);
PSD2 is future work, through a licensed provider chosen then.

**Why:** owner decision, 2026-12-14.

**How to apply:** each API is vendored and pinned before it is built against
([[rules-as-code]], `.claude/rules/vendored-inputs.md`); webhooks are
idempotent and verified by fetching from the provider
(`.claude/rules/reliability.md`). Never pick a PSD2 provider without the owner. Related: [[kvk-check-provider]].
