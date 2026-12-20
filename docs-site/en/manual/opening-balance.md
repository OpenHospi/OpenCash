<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Opening balance

The opening balance brings last year's balances into OpenCash, so your first financial year starts with the right amounts. The treasurer enters it once, for the first financial year.

![Entering the opening balance](/screenshots/en/beginbalans.webp)

1. Open **Entries** and choose **Opening balance**. The button is there in the first financial year.
2. For each balance sheet account, enter the **Opening balance** as last year's balance sheet shows it. Leave an account without a balance empty.
3. Check the **Total** at the bottom. You can book only when debit and credit are equal; OpenCash then shows **Balanced**.
4. Choose **Book**.

The opening balance becomes one entry on the first day of the financial year. Add last year's signed balance sheet to that entry as a document. When something turns out wrong, correct the entry like any other (see [Correct](./booking.md#correct)).

Everyone with a role can read the opening balance, the kascommissie included. Beside each account is the **Closing balance last year** when OpenCash knows it, with **Matches** or **Differs**.

## Switch from another package

When your books came from another package, read in its XML Auditfile Financieel (XAF 4.0 or 3.2). Every Dutch bookkeeping package makes that file for the Belastingdienst. Do that before you book anything; [Switching from another package](./switching.md) says where your package makes the file.

1. Open **Entries**, **Opening balance** and choose **Read XAF**.
2. Choose the **XAF of the last closed financial year**. When you switch in the middle of the year, also choose the **XAF of this financial year up to the switch** and the **First day in OpenCash**.
3. Choose **Read**. OpenCash checks the file and names the line of an error.
4. For each **Account in the file**, choose an **OpenCash account**, or a new one with an RGS code. Do the same for the cost centres, projects (they become sub cost centres) and btw codes in the file.
5. Choose **Confirm mapping and book**.

The opening balance then comes from the file. When you switch in the middle of the year, the entries before the switch stay as history and OpenCash books from the first day. When the file is wrong, choose **Remove file** and start again. The file itself goes into the [export](./export-and-leaving.md) of that year.
