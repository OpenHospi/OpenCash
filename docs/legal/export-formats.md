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
| VAT overview | Box, Turnover, VAT, Turnover in the return, VAT in the return |

The file name is the report's name and the financial year, such as `Trial balance 2026-2027.csv`; for the VAT overview the period. With Dutch as your language, the names and columns are Dutch.

| Format | Standard | What it holds |
|---|---|---|
| CSV | RFC 4180 | UTF-8, commas, the column names on the first line. Amounts in euros with a point: `-1234.05`. Dates as `2026-10-01` (ISO 8601). Text that starts with `=`, `+`, `-` or `@` gets a `'` in front, so a spreadsheet never reads it as a formula. |
| Excel | Office Open XML (ECMA-376), `.xlsx` | One sheet: report and financial year in A1, the column names on row 3. Amounts are numbers with two decimals. |
| PDF | PDF (ISO 32000-1) | A4, with the amounts as the app shows them: `€1,234.05`. |

## Documents

Under Documents you download every document: a PDF as you uploaded it, a photo as JPEG.

## Full export per financial year

Under Instellingen, Export en opzeggen, the treasurer or a board member downloads everything OpenCash keeps of one financial year as one ZIP file, `OpenCash 2026-2027.zip`. Every download is in the audit log. The ZIP holds:

| File | Contents |
|---|---|
| `LEESMIJ.txt` | An explanation in Dutch and English |
| `boekjaar.csv`, `perioden.csv` | The financial year and its months |
| `rekeningen.csv`, `rgs-koppeling.csv` | The chart of accounts and the RGS code of each account in this year |
| `beginbalans.csv` | The balance of each account at the start of the year |
| `boekingsregels.csv` | Every line of every entry, with the docref of its documents |
| `totalen.csv` | Debit, credit and balance per account and cost centre |
| `btw-codes.csv` | The VAT rates with their validity |
| `kostenplaatsen.csv`, `kostenplaatsgroepen.csv`, `subkostenplaatsen.csv`, `begrotingen.csv`, `begrotingsregels.csv` | The cost centres and the budget per cost centre |
| `bankrekeningen.csv`, `bankafschriften.csv`, `bankregels.csv`, `bankbestanden.csv` | The bank accounts with their IBAN, the imported statements and their lines; a statement's `bron` is `upload` or `ponto`, and a Ponto statement has no balances and no importer |
| `declaraties.csv` | Every expense claim with an expense in this year, open and rejected ones too: id, submitter, submitted at, date, description, amount, IBAN, account holder, new IBAN, docref of the receipt, status, kind, cost centre, sub cost centre, decided by, decided at, reason of a rejection, entry, paid in entry. A rejected claim loses its receipt and IBAN after 12 months and is exported without them |
| `ontvangers.csv`, `ontvanger-jaren.csv`, `betalingen-aan-personen.csv`, `vrijwilligersregeling.csv` | The register of payments to people: each payee with name and, for payments to third parties, address and date of birth; "21 or older" per calendar year; each payment in this year with date, amount, months, kind and minutes; and per calendar year the ground for the volunteer allowance scheme and whether the vereniging withholds wage tax |
| `gebruikers.csv`, `rollen.csv` | Who worked in OpenCash, with name and e-mail address |
| `auditlog.csv` | Every change, with the hash of the chain |
| `index.csv` | Each document with its entry |
| `rapporten/` | Balance sheet, statement of income and expenditure, general ledger, trial balance and cost centres as PDF |
| `documenten/` | The documents, named by their docref |
| `bankbestanden/` | The statements as the bank wrote them |
| `auditfile.xaf` | The boekjaar as the Belastingdienst's XML Auditfile Financieel 4.0 (XAF), which other bookkeeping packages read. Not for a boekjaar that reaches into three calendar years, which XAF 4.0 cannot hold. |
| `MANIFEST.sha256` | A SHA-256 checksum per file (`sha256sum -c`) |

The CSV files follow the rules above. The export does not replace the balance sheet and the statement of income and expenditure on paper (Dutch Civil Code 2:10(4)).


## Switching

As articles 15 and 16 of the verwerkersovereenkomst set out (Data Act art. 25):

1. The board picks an end date under Settings, Export and leaving. There is no notice period and it costs nothing.
2. Until that day everything works. After it you can view and download everything for 30 more days, but change nothing.
3. We help with questions, also from whoever helps you switch.
4. Then we delete everything: first your vereniging's key, then the data. Backups are clear within 35 days.

## Where the data is

The Data Act asks for this in art. 28.

- **Jurisdiction:** the servers, the database, the keys and the backups are at Hetzner Online GmbH in Germany (Falkenstein and Nuremberg), in the EU. Stichting OpenHospi is under Dutch law.
- **Measures:** every vereniging has its own key, in a key vault on our own server. Error reports, which can pass through a company outside the EU, hold no names, amounts or entries. E-mail, which can also leave the EU, names the description and the amount where that belongs, for example of a declaratie (annexes III and IV of the verwerkersovereenkomst). We check a demand from a government first, and never give more than we must (article 14 of the verwerkersovereenkomst).
