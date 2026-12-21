---
name: integrations
description: Integrations: Mollie (own payments), Congressus (sign-in, members and invoices only, through few polite requests; contributie and SEPA direct debit which Congressus makes, optional API key; no roles from groups, no declaraties in Congressus), bank statements by upload first, then PSD2 through Ponto Connect, paid by the vereniging; e-invoices received over Peppol through the vereniging's own service provider, never an own Access Point; no Conscribo koppeling (owner 2026-12-14, 2026-12-16, 2026-12-19, 2026-12-20, 2026-12-21)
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

Congressus is called politely (owner, 2026-12-19, #1054): every request goes
through one paced gate per vereniging that honours `X-RateLimit-*` and
`Retry-After`; only the member sync and the invoice sync call it, each in the
vereniging's own night slot between 01:00 and 06:00; the invoice sync reads
only the invoices changed since the last read, with a full sweep weekly; a
member webhook reads only the members it names. No page view calls
Congressus. A vereniging of 1,500 members and 2,000 invoices costs about 17
requests a night.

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

E-invoices arrive over Peppol through the vereniging's own Peppol service
provider (owner, 2026-12-20, #1155; `docs/ARCHITECTURE.md` 5.3): OpenCash runs
no Access Point and no PKI, because access goes only through a certified
provider (peppol.nl, "Aansluiten op Peppol als softwareleverancier") and the
provider holds the contract with the end user (Peppol Service Provider
Agreement v4.0.2 §9.2). Each vereniging contracts with and pays an NPa-listed
provider and links it under Koppelingen (OAuth where offered, else an API key
encrypted per vereniging); the provider is the vereniging's own processor,
not an OpenCash sub-processor. Received invoices go through the same reader
and duplicate check as the UBL upload (#28), once per provider document id.
Only a vereniging with a KvK number (0106) or btw-nummer (9944) links Peppol
(NL PASR §1; no IBAN or GLN registration); the others upload. The link is
outside the post-quantum rule, as for Ponto. Sending over Peppol is not
planned: Congressus makes the sales invoices; revisit when the 2030
e-invoicing law passes. Recommand is built against first
(`docs/research/peppol-providers.md`).

**Why:** owner decision, 2026-12-14.

**How to apply:** each API is vendored and pinned before it is built against
([[rules-as-code]], `.claude/rules/vendored-inputs.md`); webhooks are
idempotent and verified by fetching from the provider
(`.claude/rules/reliability.md`). Changing the PSD2 provider is the owner's call. Related: [[kvk-check-provider]].

**No Conscribo koppeling (owner, 2026-12-21).** Conscribo is a full bookkeeping package itself, so a vereniging that pays for it already keeps its books there; a koppeling would serve only the rare vereniging that keeps its members in Conscribo and books elsewhere (#1373, closed with the API research).

**Why:** least code for the few it would serve, and a stored username and password of another package for a sync.
**How to apply:** do not propose or build a Conscribo integration unless the owner reopens #1373.
