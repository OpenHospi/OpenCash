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

Search at the top by name or member number, or by a full IBAN or e-mail address. With the filters next to it you choose one or more values of **Kind** (member, supplier, sponsor, other), **Open** (**Receivable** or **Payable**) and **Status**. Each value shows how many relations it gives you. **Status** starts on **Active**; choose **Inactive** too for those who are no longer a member. **Clear filters** resets everything. Click a column header to sort on that column, ascending or descending. The list shows 50 relations a page; the search, filters, sort and page stay when you go back, reload the page or share the link.

![The Relations page with the Open filter on Receivable](/screenshots/en/relaties.webp)

## What is open

A booking line on a receivables or payables account names who it is under **Relation**. An expense claim, a Congressus invoice and the bank line that pays them name their relation by themselves.

Click a relation to see everything booked on it. At the top are what it still has to pay (**Receivable**) and what it still gets (**Payable**). Below is every booking with a link to it, a paperclip for each document and the **Balance** after that line. Search the descriptions, or choose values of **Financial year** and **Account** with the filters; the totals below add up the lines you then see. Sort on **Date** to put the newest at the top.

![A relation with the bookings of one financial year](/screenshots/en/relatie.webp)

The **Open items** report under **Reports** lists every relation with an open balance on a date.

## Erase personal data

When someone is no longer a member and their details are no longer needed, choose **Erase personal data** on the relation. The name, the IBAN and the member number go. The bookings stay.
