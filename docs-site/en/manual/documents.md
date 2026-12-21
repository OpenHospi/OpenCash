<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Documents

Under **Documents** are the receipts, invoices and other papers of the bookkeeping. OpenCash keeps them encrypted with your association's own key. Everyone with a role reads them; whoever may book uploads.

![The Documents page](/screenshots/en/documenten.webp)

A document is a PDF or a photo (JPEG, PNG, WebP or HEIC) of at most 10 MB. You upload at most 5 files at once. OpenCash refuses a PDF with a password and a file with known malware.

## Upload now, book later

1. Choose **Upload** and choose the files.
2. Optionally fill in **Amount, date and counterparty** as the document shows them. OpenCash then proposes a bank line.
3. The document is under **To link**.

After that you choose in the document's **⋯** menu:

- **Book from document:** a new entry that starts with the date and amount you typed, with the document attached. The form shows whether the lines match the document.
- **Details:** fill in or change the amount, date and counterparty later.

When the document belongs to an existing entry, open that entry and choose **Add document**. On a new entry you choose **Choose a file or take a photo**.

## Link to a bank line

When the document has an amount, OpenCash looks in [To process](./to-process.md) for the bank line with that amount nearest the date, and shows it as a **Suggestion**. The treasurer chooses **Link to bank line** in the **⋯** menu and then **Link**: that books the bank line and adds the document in one step.

## Archive

Linked documents are in the **Archive**. With **Filter** you search by text, counterparty, cost centre, status, date and amount. Open a document to see its pages, or choose **Download**.

## Retention

Each document shows until when OpenCash keeps it: by default 7 years after the financial year. A contract, a loan or another arrangement that runs longer gets **Current until**: a date or **Still running**. OpenCash then keeps it until 7 years after the financial year of that date. The documents of a fixed asset stay while the asset is on the balance sheet. See also [Export and leaving](./export-and-leaving.md#retention-and-deletion).
