<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Expense claims

Every member can submit an expense claim (declaratie): money you paid for the association and want back. The treasurer reviews and pays.

## Submit an expense claim

1. Open **Expense claims** and choose **New expense claim**.
2. Enter the **Date of the expense**, the **Description** and the **Amount**.
3. Under **Receipt**, choose a photo or PDF of the receipt. A photo from an iPhone (HEIC) works too.
4. Enter your **IBAN** and the **Account holder name**. When you used an IBAN before, you can choose it again. When your association signs in through Congressus, your IBAN may be filled in already.
5. Choose **Submit**.

![Your own expense claims on a phone](/screenshots/en/declaraties-indienen-telefoon.webp)

You get an e-mail and see the claim under **My expense claims**, with its status: **Submitted**, **Approved**, **Rejected** or **Paid**.

When you submit after your association's deadline, or for an expense in a closed financial year, OpenCash asks for the **Reason for submitting late**. The treasurer decides.

## Review

<video controls preload="metadata" width="1440" height="900" aria-label="Video: approve, book and pay out an expense claim">
  <source src="/videos/en/declaratie-beoordelen.webm" type="video/webm">
  <track kind="captions" src="/videos/en/declaratie-beoordelen.vtt" srclang="en" label="English" default>
</video>

Under **Expense claims**, **Review**, the queue is on the left and the chosen claim on the right, with the receipt, who submitted it, the date, the amount and the IBAN. OpenCash warns at **New IBAN** (the member has not used this IBAN before) and at **Submitted late**.

![Reviewing expense claims](/screenshots/en/declaraties-beoordelen.webp)

Choose **Approve** or **Reject** first. After each decision OpenCash chooses the next claim in the queue.

**Approve** opens the fields to book it. They start empty and are all required.

1. Choose the **Kind**: Purchase for the association or Own costs.
2. Choose the **Account**, the **Cost centre** and, when that cost centre has them, the sub cost centre.
3. When the association is liable for btw, choose the **VAT on the receipt**: 21%, 9% or No btw. With a tariff, check the **Btw amount** and tick when the receipt is an invoice on which the VAT can be deducted.
4. Choose **Book**. OpenCash books the cost against the expense claims payable, with the receipt attached.

OpenCash warns when the cost centre goes over its budget with this booking; you can still book it.

![Approve and book](/screenshots/en/declaraties-goedkeuren.webp)

**Reject** asks for a **Reason**. Choose **Confirm rejection**; the member gets an e-mail with the reason.

![Reject with a reason](/screenshots/en/declaraties-afwijzen.webp)

You do not approve your own claim; a second person does. On a phone you open a claim by tapping it. The keyboard shortcuts are behind the info icon.

Under **All expense claims**, the treasurer, the treasurer-elect and the kascommissie see every claim of the year. Search by description or person, filter on **Status** and **Submitted by**, and click a column header to sort.

## Pay out

Under **Expense claims**, **Pay out** are the approved claims waiting for payment.

1. Under **Pay from**, choose the association's bank account.
2. Choose the claims, or **Choose all**.
3. Choose **Download SEPA file** and upload that file in your bank's online banking.

OpenCash makes a SEPA file for accounts at ABN AMRO, ING, de Volksbank (ASN Bank, SNS, RegioBank) and Rabobank. At another bank you choose **Pay yourself** and make the transfers at the bank.

A claim stays in one file until you choose **Release**. **Download again** gives the same file once more; your bank then recognises it as the same. When the bank statement arrives, [To process](./to-process.md) settles each claim and it becomes **Paid**.

The board, the treasurer-elect and the kascommissie see Pay out too; only the treasurer makes a file or releases a claim.

## Settings

Under **Settings**, **Expense claims** the treasurer sets the **Deadline for submitting**: the number of days after the expense, 60 by default. A later claim is never refused, but asks for a reason.

A rejected claim loses its receipt and IBAN by itself 12 months after the rejection. The decision and the reason stay.
