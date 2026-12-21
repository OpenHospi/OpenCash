<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Congressus

You connect Congressus in two ways, apart or together:

- **Sign in with Congressus:** members and the board sign in through your Congressus website. Members get in only when the API key is saved as well. See [Association sign-in](./association-sign-in.md).
- **The API key:** OpenCash reads the members and the sales invoices from Congressus.

The treasurer sets up both, once the OpenCash team has approved the association. OpenCash reads members and invoices and changes nothing in them. The only thing OpenCash creates in Congressus is a webhook, so Congressus reports a changed member at once.

## Save the API key

1. In Congressus Manager, make a user of its own for OpenCash, in a user group of its own. Under **Instellingen** > **Gebruikersgroepen**, tab **Rechten**, give that group **Alleen bekijken** for Leden and the sales invoices, and **Volledige toegang** for Webhooks. Make an API key for it (see [Toegang tot de Congressus API](https://support.congressus.nl/nl/articles/2781242-toegang-tot-de-congressus-api)).
2. In OpenCash, open **Settings**, **Integrations**, choose the Congressus card, choose **Connect** and paste the **API key**.

![Congressus under Integrations](/screenshots/en/congressus.webp)

OpenCash checks the key with Congressus, keeps it encrypted and never shows it again. **Replace** sets a new key, **Disconnect** makes OpenCash forget it. When the key has expired, the page says so; extend it in Congressus Manager and save it again.

## Members

Every night OpenCash reads the members of the **Member statuses** you tick and keep with **Save**; by default every status except archived and deceased. Each member becomes a [relation](./relations.md) with their member number and IBAN. Congressus reports a changed member at once through the webhook. When Congressus refuses that webhook, the page says so; then give the user group full access to Webhooks.

When you switch on **Members may sign in and submit expense claims**, members of those statuses sign in through your Congressus website, without an invitation. That works only when Congressus is also connected under **Sign-in**. You give a role separately under Users and roles.

## Sales invoices

Every night OpenCash reads the sales invoices of the open financial years, or at once with **Fetch now**, which reads the members again too. Your Congressus needs its financial module for that. When OpenCash refuses an invoice, the page names its number and the field; fix the invoice in Congressus and choose **Fetch now**.

Each invoice waits in [To process](./to-process.md) under **Congressus invoices** as a proposal: the receivable, the btw per rate and the revenue, on membership fees, donations or the account you remembered per kind of invoice and rate.

- Choose **Book**, optionally with **Remember** for the next invoices of that kind.
- An invoice you do not want in OpenCash, you **Skip**.
- A credit invoice books the other way round.
- An uncollectible invoice you book with **Write off** on uncollectible membership fees.

## Direct debit and storno

When Congressus collects the invoices by direct debit, To process recognises the bank line of the collection and proposes **Book as direct debit**: the invoices leave the receivables in one click. For a storno, choose **Book as storno**; the invoice is open again. When a bank line differs from its invoices, OpenCash shows the difference.
