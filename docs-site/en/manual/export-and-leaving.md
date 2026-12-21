<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Export and leaving

## The full export

Under **Settings**, **Export and leaving** you download everything of a financial year in one ZIP file: choose the year at the top right and choose **Download**. The treasurer, the board and the treasurer-elect can do this. Every export is in the association's log.

![Export in the settings](/screenshots/en/export.webp)

The file holds:

- the general ledger and the other tables as CSV, and the reports as PDF;
- the documents, with an `index.csv`;
- the expense claims and the register of payments to people;
- for an association liable for btw, the btw overview of each return period;
- `auditfile.xaf`: the year as an XML Auditfile Financieel, which every other Dutch bookkeeping package reads;
- in the first financial year, the XAF file from your previous package;
- a `LEESMIJ` (read me) and a `MANIFEST.sha256` with the checksums.

The page [opencash.nl/juridisch/export](https://opencash.nl/juridisch/export) describes every column and format.

## Leaving OpenCash

When your association wants to stop with OpenCash, a board member chooses the last day.

1. Under **Leave**, choose the **End date**.
2. Tick **The association keeps its own records, for 7 years**. The law puts that duty on the association.
3. Choose **Leave OpenCash**.

The board and the association's general e-mail address get an e-mail, and every page shows the date. Everything works until that day. Every board member can move the date: choose a new **End date**, tick the retention box again and choose **Move the end date**. **Withdraw the notice** withdraws it.

After the end date you can still read and export everything for 30 days. Download the export of every year in that time: after it, that is your only copy.

During those 30 days any board member can still withdraw the notice with **Withdraw the notice**. Everything then works again at once, the connections too. A withdrawal, before or after the end date, mails the board and the general e-mail address who withdrew the notice and that the association stays. This is not possible for an association that OpenCash rejected or restricted, or whose liquidation has ended.

![Withdrawing the notice during the 30 read-only days](/screenshots/en/opzegging-intrekken.webp)

After those 30 days OpenCash deletes the administration by itself, the key first. You get a confirmation. The backups expire within 35 days after that.

When the association is dissolved, OpenCash keeps working during the liquidation. After the liquidation ends, the liquidator has 90 days for the export.

## Retention and deletion

While your association uses OpenCash, OpenCash keeps each financial year for 7 years after its end, and one year more. Then OpenCash deletes the year with its documents and bank files. Three months before, the board gets one notice, with the date on or after which it happens. A document that stays current longer, such as a running contract, stays longer (see [Documents](./documents.md#retention)).

When nobody with a role signs in for 24 months, the board gets one notice. The Mollie connection then ends and OpenCash stops reading Congressus. Everything else keeps working, and nothing is deleted early. When someone with a role signs in again, OpenCash reads Congressus again.

Nothing is ever deleted while an order to preserve data runs.
