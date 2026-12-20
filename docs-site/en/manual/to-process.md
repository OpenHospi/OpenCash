<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# To process

Under **Entries**, **To process** waits everything that still needs an entry: the lines of your [bank statements](./bank.md) and of [Ponto](./ponto.md), the recurring bookings, the days of [Mollie](./mollie.md) and the invoices of [Congressus](./congressus.md). Everyone with a role sees the list; the treasurer processes it.

![The To process page with bank lines](/screenshots/en/te-verwerken.webp)

## Book a bank line

Each line shows the **Counterparty** and, when OpenCash has one, a **Proposal**: the relation of the IBAN with its open item, a recurring booking, a Congressus direct debit or the payout of expense claims.

1. Choose **Book**.
2. Choose the **Contra account**, and for an income or expense account the **Cost centre**. When the association is liable for btw, choose the btw as well, as in [Booking](./booking.md#btw).
3. When OpenCash does not know the IBAN yet, one click makes the counterparty a new [relation](./relations.md).
4. Change the **Description** when needed and choose **Book**.

When you uploaded the receipt already, link it from [Documents](./documents.md#link-to-a-bank-line): that books the line and adds the receipt in one step.

When you do not know yet where a line belongs, book it on **Suspense**. That is a transit account: while it holds an amount, To process shows it at the top. Book the line properly later with a journal entry.

## Special lines

- **Possible duplicate:** a line with the same date, amount and counterparty was read already. Choose **Is a duplicate** or **Keep both**.
- **In another currency:** enter the **Amount in euro** the bank debited or credited, and book the line.
- **Changed by the bank:** the bank changed a booked line. You see the old and the new value. Correct the entry when needed and choose **Seen**.

## Recurring bookings

On the date of a [recurring booking](./booking.md#copy-and-repeat) it waits here. Choose to book it, which opens the form, or **Skip**. When the payment arrives at the bank, the bank line proposes the recurring booking.
