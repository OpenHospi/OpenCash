<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Booking

The treasurer books, and so does every board member with **May book** (see [Users and roles](./users-and-roles.md)).

Open **Entries** and choose **New entry**. At the top, choose the kind of entry.

## Money out

For an expense: a receipt, an invoice or a payment.

1. Under **Paid from**, choose the cash or bank account.
2. On each line, enter the **Category** (the expense account), the **Cost centre** and the **Amount**. With **Add line** you split a receipt over more categories or cost centres.
3. Enter the **Date** and the **Description** and choose **Book**.

## Money in

The same as Money out, for receipts. Under **Received in**, choose the cash or bank account, and an income account on each line.

## Transfer

Moves money between two of the association's own accounts, such as from the bank to the cash box. Choose **From**, **To** and the amount.

## Journal

For everything that is not money out, money in or a transfer. On each line you enter an account and an amount under **Debit** or **Credit**. You can book only when debit and credit are equal; OpenCash then shows **Balanced**.

## Btw

When the association is liable for btw (Dutch VAT) on the date of the entry, each line of Money out and Money in takes a **Btw** rate: 21%, 9% or no btw. The amount includes btw. OpenCash works out the **Btw amount** with the rate of that date.

When the receipt shows a different btw amount, change it. OpenCash shows **Btw differs from the tariff** and asks for a reason.

![A new Money out entry with btw](/screenshots/nieuwe-boeking-btw.png)

The treasurer sets the btw status under **Settings**, **Btw and vpb**: choose a **Start date**, choose Liable for btw, KOR or Not liable for btw, and choose **Record status**. An earlier status keeps applying to entries before the start date.

## Add a receipt or invoice

- On a new entry: under **Document**, choose **Choose a file or take a photo**.
- On a booked entry: choose **Add document**.
- Upload first and book later: open **Documents** and choose **Upload**. The document stays under **To link** until you link it to an entry or make an entry from it with **Book from document**. Linked documents are in the **Archive**.

A document is a PDF or a photo (JPEG, PNG or WebP) of at most 10 MB. You upload at most 5 files at once.

![The Documents page](/screenshots/documenten.png)

## Drafts

When you are not done yet, choose **Save as draft**. Only you see your drafts. A draft is not booked and has no number. You find them under **Entries**, **Drafts**. Open a draft to finish and book it, or remove it.

## Correct

A booked entry never changes. When something is wrong, open the entry and choose **Correct**.

1. Change what was wrong.
2. Enter a **Reason**.
3. Choose **Correct and book**.

OpenCash records two entries at once: a reversal that undoes the original, and the corrected entry. The original then shows **Corrected by**, the new entry **Corrects**. You correct an entry once; when the corrected entry is wrong too, correct that one.

![Correcting an entry](/screenshots/corrigeren.png)

![An entry that corrects another](/screenshots/boeking.png)
