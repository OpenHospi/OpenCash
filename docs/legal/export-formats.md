<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Export and switching

What you can take out of OpenCash, in which formats, and how you switch. This is the register the Data Act asks for (Regulation (EU) 2023/2854, art. 26(b)).

## Reports

Under Reports you download every report of a financial year as Excel, CSV or PDF. The columns:

| Report | Columns |
|---|---|
| General ledger | Account, Kind, Closing balance |
| General ledger of one account | Description, Date, Entry, Cost centre, Debit, Credit, Balance |
| Trial balance | Account, Kind, Debit, Credit |
| Balance sheet | Account, Amount, Prior year |
| Income and expenditure | Account, Kind, Amount, Prior year |
| Cost centres | Cost centre, Actual Income, Actual Expenses, Balance. With a budget, Income and Expenses of every budget shown come first, and Difference from budget replaces Balance. |
| One cost centre | Sub cost centre, Income, Expenses, Balance |
| VAT overview | Box, Turnover, VAT |

The file name is the report's name and the financial year, such as `Trial balance 2026-2027.csv`; for the VAT overview the period. With Dutch as your language, the names and columns are Dutch.

| Format | Standard | What it holds |
|---|---|---|
| CSV | RFC 4180 | UTF-8, commas, the column names on the first line. Amounts in euros with a point: `-1234.05`. Dates as `2026-10-01` (ISO 8601). Text that starts with `=`, `+`, `-` or `@` gets a `'` in front, so a spreadsheet never reads it as a formula. |
| Excel | Office Open XML (ECMA-376), `.xlsx` | One sheet: report and financial year in A1, the column names on row 3. Amounts are numbers with two decimals. |
| PDF | PDF (ISO 32000-1) | A4, with the amounts as the app shows them: `€1,234.05`. |

## Documents

Under Documents you download every document: a PDF as you uploaded it, a photo as JPEG.

## Planned

- **Coming soon:** the full export per financial year as one ZIP file, with everything in annex V of the [verwerkersovereenkomst](/juridisch/verwerkersovereenkomst). This page will then name every file and its columns.
- **Coming soon:** the Auditfile Financieel (XAF), which other bookkeeping packages read.

## Switching

As articles 15 and 16 of the verwerkersovereenkomst set out (Data Act art. 25):

1. The board picks an end date. There is no notice period and it costs nothing.
2. Until that day everything works. After it you can view and download everything for 30 more days, but change nothing.
3. We help with questions, also from whoever helps you switch.
4. Then we delete everything: first your vereniging's key, then the data. Backups are clear within 35 days.

## Where the data is

The Data Act asks for this in art. 28.

- **Jurisdiction:** the servers, the database, the keys and the backups are at Hetzner Online GmbH in Germany (Falkenstein and Nuremberg), in the EU. Stichting OpenHospi is under Dutch law.
- **Measures:** every vereniging has its own key, in a key vault on our own server. Error reports and e-mail, which can pass through companies outside the EU, hold no amounts or entries. We check a demand from a government first, and never give more than we must (article 14 of the verwerkersovereenkomst).
