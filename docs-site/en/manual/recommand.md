<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Recommand (Peppol)

Over Peppol, suppliers send their invoice as an e-invoice straight to the association. OpenCash receives it through Recommand, a Peppol service provider. Recommand is a service of another company: **the association makes its own account at Recommand and pays it itself**; the prices are at Recommand. The treasurer connects it, once the OpenCash team has approved the association.

Peppol works only with a KvK number or a VAT ID of the association. Without either, upload e-invoices under [Documents](./documents.md).

## An account at Recommand

Make the account at Recommand on the association's general or board address, such as `bestuur@`, not on your own address. Then a change of board leaves the link as it is. Register the association at Recommand with its KvK number or VAT ID.

## Connect

1. Open **Settings**, **Integrations**, choose the Recommand (Peppol) card and choose **Connect**.
2. Sign in at Recommand with the association's account. Choose one team, the association's, and allow OpenCash to read documents and mark them as read, read the team's companies, and create and delete its own webhook. OpenCash asks nothing more.
3. You come back to OpenCash. It checks that a company in the team receives on the association's KvK number or btw-id, then fetches the invoices at once. When none does, OpenCash links nothing and the page says so.

![Recommand under Integrations](/screenshots/en/recommand.webp)

## Fetching

OpenCash fetches the received invoices every day, and at once when you choose **Fetch now**. Each invoice goes to [Documents](./documents.md) and [To process](./to-process.md), like an e-invoice you upload yourself: OpenCash checks the amounts, keeps the XML file as the source document and proposes the purchase booking. An invoice that is in OpenCash already does not come in a second time.

The page shows the Peppol address the association receives on, as soon as the link stands, and when OpenCash last fetched. When OpenCash could not read an invoice, it is listed under **Not read** with the sender and the reason.

When you link, OpenCash signs up with Recommand itself, so it fetches a new invoice as soon as Recommand receives it. OpenCash also fetches every day. You set nothing up in Recommand.

## Action needed

When Recommand refuses access, for instance because the account left the team or the link did not work for 30 days, the card shows **Action needed**. Choose **Connect again** and sign in with the association's account. When Recommand cannot be reached, the page says so for the last fetch.

## Disconnect

Choose **Disconnect** on the Recommand page. OpenCash revokes its access at Recommand. What was read stays. You end the account itself at Recommand.
