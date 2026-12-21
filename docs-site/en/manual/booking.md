<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Booking

The treasurer books, and so does every board member with **May book** (see [Users and roles](./users-and-roles.md)).

Open **Entries** and choose **New entry**. At the top, choose the kind of entry.

## Money out

For an expense: a receipt, an invoice or a payment.

1. Enter the **Date** and, under **Paid from**, choose the cash or bank account.
2. On each line, enter the **Category** (the expense account), the **Cost centre**, optionally the **Sub cost centre**, and the **Amount incl. btw**. With **Add line** you split a receipt over more categories or cost centres.
3. Enter the **Description** and choose **Book**.

![A new Money out entry split over two lines with 9% and 21% btw](/screenshots/en/nieuwe-boeking.webp)

When you choose an asset account as the category, such as Inventaris, the booking also makes the fixed asset. Under the line you then see **Asset name**, with the description as the name, and **Years**, from the fixed asset settings. The line needs a cost centre. See [Fixed assets](./fixed-assets.md).

With a capitalisation threshold set, a hint shows under the line: **Below the capitalisation threshold** for a small amount on an asset account, and **Above the capitalisation threshold** for a large amount on Kleine aanschaffingen. The button beside it moves the line to the other account. You may ignore the hint.

## Money in

The same as Money out, for receipts. Under **Received in**, choose the cash or bank account, and an income account on each line.

## Transfer

Moves money between two of the association's own accounts, such as from the bank to the cash box. Choose **From**, **To** and the amount.

## Journal

For everything that is not money out, money in or a transfer. On each line you enter an account and an amount under **Debit** or **Credit**. You can book only when debit and credit are equal; OpenCash then shows **Balanced**.

## Btw

When the association is liable for btw (Dutch VAT) on the date of the entry, each line of Money out and Money in takes a **Btw** rate: 21%, 9% or no btw. The amount includes btw. OpenCash works out the **Btw amount** with the rate of that date.

When the receipt shows a different btw amount, change it. OpenCash shows **Btw differs from the tariff** and asks for a reason.

The treasurer sets the btw status under **Settings**, **Btw and vpb** (see [Btw and vpb](./vat.md)).

## Add a receipt or invoice

Under **Document**, choose **Choose a file or take a photo**. That works on every kind of entry. When you uploaded the receipt already, book from the document: the receipt then shows beside the form. See [Documents](./documents.md).

![An entry booked from an uploaded receipt, with the receipt beside the form](/screenshots/en/boeken-vanuit-document.webp)

## Drafts

When you are not done yet, choose **Save as draft**. Only you see your drafts. A draft is not booked and has no number. You find them under **Entries**, **Drafts**. Open a draft to finish and book it, or remove it.

## Correct

A booked entry never changes. When something is wrong, open the entry and choose **Correct**.

![Filling in a correction of a posted entry](/screenshots/en/corrigeren.webp)

1. Change what was wrong.
2. Enter a **Reason**.
3. Choose **Correct and book**.

OpenCash records two entries at once: a reversal that undoes the original, and the corrected entry. The original then shows **Corrected by**, the new entry **Corrects**. You correct an entry once; when the corrected entry is wrong too, correct that one.

![An entry that corrects another](/screenshots/en/boeking-correctie.webp)

## Copy and repeat

- **Copy** on a booked entry opens a new entry with the same lines.
- **Repeat** on the form of a new entry saves it as a recurring booking: choose **How often** (Every month, Every quarter or Every year), and optionally an end date and the counterparty's IBAN. The treasurer does this. On each date the booking waits in [To process](./to-process.md), to book or skip. You find them under **Entries**, **Recurring**, where you also stop one.

## Remove personal data

When a booked entry holds personal data that does not belong there, the treasurer takes it out with **Remove personal data**. Choose **What** (the description, the reason, the file name or counterparty of a document, or one page) and **Why**. The text becomes a placeholder and a page becomes blank. Amounts, accounts and dates stay.

## Find a booking

**Boekingen** shows the bookings of the financial year in the top bar, the newest first. Search by description or number, or choose values of **Cost centre**, **Kind** (Money out, Money in, Transfer or Journal) and **Correction** with the filters. Each value shows how many bookings it gives you. Click a column header to sort, and a booking to open it. The list shows 50 bookings a page; the search, filters, sort and page stay when you go back or share the link.
