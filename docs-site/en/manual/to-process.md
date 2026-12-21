<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# To process

Under **Entries**, **To process** waits everything that still needs an entry: the lines of your [bank statements](./bank.md) and of [Ponto](./ponto.md), the recurring bookings, the days of [Mollie](./mollie.md) and the invoices of [Congressus](./congressus.md). The treasurer processes the list; the treasurer-elect reads along.

![The To process page with bank lines](/screenshots/en/te-verwerken.webp)

At the top sits each bank account with the balance of the bank and of the ledger. Click an account to see only its lines. Click it again, or choose **All accounts**, to see every line. Below the bank lines follow the invoices of Congressus, the days of Mollie and the recurring bookings, each only when something waits.

## Book a bank line

Each line shows the **Counterparty** and, when OpenCash has one, a **Proposal**: the relation of the IBAN with its open item, a recurring booking, a Congressus direct debit or the payout of expense claims.

1. Choose **Book** behind the line, or **Process** when OpenCash has no proposal.
2. Choose the **Contra account**, and for an income or expense account the **Cost centre**. When the association is liable for btw, choose the btw as well, as in [Booking](./booking.md#btw).
3. When you choose a debtors or creditors account, choose the [relation](./relations.md) under **Relation**. When OpenCash does not know the IBAN yet, **New relation: &lt;name&gt;** makes one of the counterparty.
4. Change the **Description** when needed and choose **Book**.

When you uploaded the receipt already, link it from [Documents](./documents.md#link-to-a-bank-line): that books the line and adds the receipt in one step.

When you do not know yet where a line belongs, book it on **Suspense**. That is a transit account: while it holds an amount, To process shows it at the top. Book the line properly later with a journal entry.

## Special lines

- **Possible duplicate:** a line with the same date, amount and counterparty was read already. In the **⋯** menu, choose **Is a duplicate** or **Keep both**.
- **In another currency:** enter the **Amount in euro** the bank debited or credited, and book the line.
- **Changed by the bank:** the bank changed a booked line. You see the old and the new value. Correct the entry when needed and choose **Seen**.

## Recurring bookings

On the date of a [recurring booking](./booking.md#copy-and-repeat) it waits here. Choose **Book** to open the form, or **Skip**. When the payment arrives at the bank, choose **Book as &lt;description&gt;** on that bank line: that books the line at once.
