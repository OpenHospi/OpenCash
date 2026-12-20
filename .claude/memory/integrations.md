---
name: integrations
description: Integrations: Mollie (own payments), Congressus (sign-in, members and invoices only, contributie and SEPA direct debit which Congressus makes, optional API key; no roles from groups, no declaraties in Congressus), bank statements by upload first, then PSD2 through Ponto Connect, paid by the vereniging (owner 2026-12-14, 2026-12-16, 2026-12-19)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

OpenCash integrates with Mollie (the vereniging's own contribution and
ticket payments, booked through a Mollie-saldo tussenrekening under the
vorderingen on RGS `BVorTusTon` (never liquide middelen: BW 2:372 lid 1,
Wft art. 3:29c lid 2; owner 2026-12-15), gross (Wet OB 1968 art. 8), with the
settlement transfer proposed in "Te verwerken" (`docs/ARCHITECTURE.md`
5.1); Mollie Connect per tenant; never
billing of OpenCash customers, [[free-forever-donations]]), Congressus and the
bank.

Congressus holds the members, the contributie invoices and the SEPA
direct-debit mandates, and produces the direct-debit batch file the
vereniging uploads to its bank itself (Congressus API v3.0 `SDDMandate`,
`SaleInvoice.use_direct_debit`, `BankMutation.is_sdd`; Congressus support
"Incasseren van facturen"). OpenCash never produces a SEPA direct-debit file:
it reads the collected batch and any storno from the bank statement and
matches them to the Congressus invoices.

Sign-in with Congressus (OIDC, one issuer per website) and an optional
Congressus API key per vereniging. Congressus has no declaraties module and
no ledger, so OpenCash adds declaraties next to it, prefilling name, e-mail and
(a per-vereniging setting, default on) IBAN and BIC; the
member confirms the IBAN and gives the tenaamstelling, which Congressus does
not hold. Congressus serves OpenCash for three things only: sign-in, members
and invoices (owner, 2026-12-19, #1056). OpenCash reads no Congressus groups
and proposes no role from them; the penningmeester gives every role under
Gebruikers en rollen, as at a vereniging without Congressus, and every member
may submit declaraties ([[kostenplaatsen]]). Congressus always reports `amr: ["pwd"]`, so OpenCash
asks its own second factor of every full-ledger role (owner, 2026-12-14, 2026-12-16;
`docs/ARCHITECTURE.md` 4.4 and 4.5).

OpenCash reads Congressus `GET /v30/bank` only as a hint and writes nothing
back to Congressus (a vereniging that wants its Congressus invoices marked
paid uploads the statement there too); Congressus invoices stay proposals until Congressus
documents a final status, and a Mollie settlement is one proposal confirmed
with one click, fully automatic only as a setting that is off by default
(owner, 2026-12-15; `docs/ARCHITECTURE.md` 4.12).

Bank data arrives by manual statement upload first ([[bank-manual-upload-first]]).
The PSD2 link goes through Ponto Connect (Isabel NV; owner, 2026-12-16;
#181): each vereniging contracts with Ponto and pays Ponto itself, and the
post-quantum rule does not apply to that link ([[post-quantum-required]]); the vereniging links it once with OAuth and PKCE over mTLS, and unlinking ends the integration at Ponto (`docs/ARCHITECTURE.md` 5.2).

**Why:** owner decision, 2026-12-14.

**How to apply:** each API is vendored and pinned before it is built against
([[rules-as-code]], `.claude/rules/vendored-inputs.md`); webhooks are
idempotent and verified by fetching from the provider
(`.claude/rules/reliability.md`). Changing the PSD2 provider is the owner's call. Related: [[kvk-check-provider]].
