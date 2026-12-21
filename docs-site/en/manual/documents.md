<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Documents

Under **Documents** are the receipts, invoices and other papers of the bookkeeping. OpenCash keeps them encrypted with your association's own key. Everyone with a role reads them; whoever may book uploads.

![The Documents page](/screenshots/en/documenten.webp)

A document is a PDF or a photo (JPEG, PNG, WebP or HEIC) of at most 10 MB. You upload at most 5 files at once. OpenCash refuses a PDF with a password and a file with known malware.

## Upload now, book later

<video controls preload="metadata" width="1440" height="900" aria-label="Video: upload an invoice and book it from the document">
  <source src="/videos/en/boeken-vanuit-document.webm" type="video/webm">
  <track kind="captions" src="/videos/en/boeken-vanuit-document.vtt" srclang="en" label="English" default>
</video>

1. Choose **Upload** and choose the files.
2. Optionally fill in **Amount, date and counterparty** as the document shows them. OpenCash then proposes a bank line.
3. The document is under **To link**.

After that you can:

- **Book from document:** a new entry that starts with the date and amount you typed, with the document attached. The form shows whether the lines match the document.
- **Link** it to an existing entry.

You can also add a document on the entry itself, with **Add document**, or on a new entry with **Choose a file or take a photo**.

## Link to a bank line

When the document has an amount, OpenCash looks in [To process](./to-process.md) for the bank line with that amount nearest the date, and shows it as a **Suggestion**. The treasurer chooses **Link**: that books the bank line and adds the document in one step.

## Archive

Linked documents are in the **Archive**. Search by name, counterparty or entry, choose **Status** and **Cost centre** with the filters, and set a period with **Date** and the amount of the entry with **Amount**. Click a column header to sort; the list shows 50 documents a page. Open a document to see its pages, or choose **Download**.

## Retention

Each document shows until when OpenCash keeps it: by default 7 years after the financial year. A contract, a loan or another arrangement that runs longer gets **Current until**: a date or **Still running**. OpenCash then keeps it until 7 years after the financial year of that date. The documents of a fixed asset stay while the asset is on the balance sheet. See also [Export and leaving](./export-and-leaving.md#retention-and-deletion).
