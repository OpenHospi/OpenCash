<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Relations

Under **Relations** are the members, suppliers, sponsors and others the association exchanges money with. Everyone with a role reads them; only the treasurer adds, edits or erases them.

## Add a relation

1. Choose **Add relation**.
2. Enter the **Name**, choose the **Kind** (Member, Supplier, Sponsor or Other) and optionally enter the **IBAN**.
3. Choose **Save**.

With an IBAN, [To process](./to-process.md) recognises the relation by its bank lines. A bank line from an unknown IBAN becomes a relation there with one click. With a [Congressus](./congressus.md) connection the members come in by themselves, with their member number and IBAN.

## Find a relation

Search at the top by name or member number, or by a full IBAN or e-mail address. Next to it, choose **All**, **Open** (something is open today), **Members** or **Non-members**, and sort by name or by open amount. Someone who is no longer a member and has nothing open shows only with **Show inactive**. The list shows 50 relations a page; the search stays when you go back or reload the page.

![The Relations page with the Open filter](/screenshots/en/relaties.webp)

## What is open

A booking line on a receivables or payables account names who it is under **Relation**. An expense claim, a Congressus invoice and the bank line that pays them name their relation by themselves.

Click a relation to see everything booked on it. At the top are what it still has to pay (**Receivable**), what it still gets (**Payable**) and the **Total booked**. Below is every booking with a link to it, a paperclip for each document and the **Balance** after that line. Choose a financial year to see only that year, with the totals below, or search the descriptions.

![A relation with the bookings of one financial year](/screenshots/en/relatie.webp)

The **Open items** report under **Reports** lists every relation with an open balance on a date.

## Erase personal data

When someone is no longer a member and their details are no longer needed, choose **Erase personal data** on the relation. The name, the IBAN and the member number go. The bookings stay.
