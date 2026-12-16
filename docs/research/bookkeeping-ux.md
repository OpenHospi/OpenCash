<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Booking and ledger screens: what the industry does, and what OpenCash should do

Research date 2026-12-16. Sources are official help centres, product pages and API docs unless marked **3P** (third party) or **forum** (the vendor's own user forum). WebFetch summarises pages through a smaller model, so a quote is the excerpt it reported. Where a page could not be read, this says so.

## Verdict in brief

The owner's doubt is justified. Across the 15 products studied, a manual journal ("memoriaal", "journal entry") is never the main way to record a transaction. Every product leads with the bank: imported bank lines are processed one by one and linked to an invoice, a receipt, a declaratie or straight to an account. The memoriaal is a secondary form, often hidden, and several vendors tell users they usually do not need it. The general ledger is almost never a top-level screen; users reach the lines of an account by clicking a figure in the balans or the resultatenrekening, or from the chart of accounts. A screen called "Nieuwe boeking" with debit/credit lines as the first thing a student penningmeester meets runs against the industry pattern.

OpenCash's core (v0.1.0) has no bank import yet, so the memoriaal is the only way in for now. The recommendation (section 9) is to keep the journal form as the expert path, and to give non-accountants a "geld in / geld uit" form that writes the same balanced journal entry, until "Te verwerken" bank lines arrive in the pilot.

## Sources that could not be read

- **Xero Central** (central.xero.com): every article redirects to a login. Xero facts come from xero.com guides, developer.xero.com and productideas.xero.com (forum).
- **Twinfield**: no public help found; wolterskluwer.com returned 403. **Davilex**: only manual PDFs, not read.
- **e-Boekhouden.nl**: the most complete public source is the 2021 manual (v1.1); the current screens may differ.
- **Exact Online**: read through a browser; the ledger view, dashboard and terminology were not verified.
- **FreeAgent** and **Wave**: their Zendesk centres refuse bots; the articles were read through the public Zendesk JSON in a browser.
- **ABN AMRO** and **Rabobank** vereniging pages returned 503/403; their content is known from search snippets only.

---

## 1. Navigation and information architecture

### What the products show

| Product | Top level (as documented) | Chart of accounts | Financial year / lock | Settings |
|---|---|---|---|---|
| Moneybird | Overzicht, Facturen, Inkomend, Bank, Rapporten, Projecten, Instellingen | Instellingen > Boekhouding > Categorieën | Instellingen > Boekhouding > Periode vergrendelen | Left settings menu: Bedrijf, Facturen en offertes, Boekhouding, Bank, Administratie (users), Koppelingen ([settings](https://www.moneybird.nl/helpcenter/nl/articles/769803-nieuwe-indeling-van-de-instellingen)) |
| e-Boekhouden (2021) | Boekhouden > Invoeren (Facturen, Afschrift/bonnetjes, Memoriaal, Importeren); Overzichten (Balans, Winst & Verlies, Grootboek, Mutaties, Open posten); Aangiftes; Kostenplaatsen; Beheer | Beheer > Inrichting > Grootboekrekeningen | Boekingsperiodes afsluiten en heropenen | Beheer > Inrichting ([manual](https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf)) |
| SnelStart Web | Financieel (Dashboard, Beginbalans en Memoriaal, Jaarafsluiting), Kas en bank, Grootboeken | Grootboeken | Financieel > Jaarafsluiting | ([features](https://kennispleinweb.snelstart.nl/nl/functionaliteiten-in-snelstart-web)) |
| Conscribo | Transacties, Boekhouden/Financieel (Boekingen, Overzichten: Resultaat & Balans, Begroting; Journaal), Instellingen (Boekingsperiode, Financiële instellingen) | Instellingen | Boekingsperiodes, closed after ALV approval | ([memoriaal](https://www.conscribo.nl/aan-de-slag/memoriaal-boeking/)) |
| Rompslomp | Betalingen, Boekhouding, Instellingen | Boekhouding | Instellingen > Boekhouding > "Boekhouding op slot zetten" ([lock](https://rompslomp.nl/support/boekhouding/boekjaar-afsluiten)) | Instellingen |
| Xero | Home, Sales, Purchases, Tax, Reporting, Accounting, Payroll, Contacts, Projects; settings on one page from the organisation menu ([navigation](https://www.xero.com/campaign/new-homepage-navigation/)) | Accounting menu (not verified) | Period lock date and end-of-year lock date on the organisation ([API](https://developer.xero.com/documentation/api/accounting/organisation)) | Organisation menu |
| QuickBooks Online | + Create, Bookmarks, Home, Feed, Reports, All apps (Accounting, Expenses, Sales, …) ([nav](https://quickbooks.intuit.com/learn-support/en-uk/help-article/bookkeeping-processes/understand-navigation-menu-quickbooks-intuit/L310NeoHY_GB_en_GB)) | All apps > Accounting > Chart of accounts | Settings > Advanced > "Close the books" ([closing](https://quickbooks.intuit.com/learn-support/en-us/help-article/customer-company-settings/edit-closed-books/L76xHuaZ5_US_en_US)) | Gear menu |
| FreeAgent | Overview, Work, Banking, Accounting; Settings drop-down | Settings > Accounting Categories ([categories](https://support.freeagent.com/hc/en-gb/articles/115001224064)) | Settings > Account Locking ([locking](https://support.freeagent.com/hc/en-gb/articles/115001222324)) | Top-right Settings |
| Wave | Dashboard, Accounting (Transactions, Chart of Accounts), Reports, Payroll ([dashboard](https://support.waveapps.com/hc/en-us/articles/48497863638548)) | Accounting > Chart of Accounts (tabs Assets, Liabilities, Income, Expense, Equity) | none found | Settings |
| Sage Accounting | Summary, Banking, Adjustments, Reporting, … (full list not verified) | Settings > Business settings > Chart of Accounts | Year End Lockdown date in Accounting Dates & VAT | Settings |
| Odoo | Dashboard, Customers, Vendors, Accounting, Reporting, Configuration ([get started](https://www.odoo.com/documentation/18.0/applications/finance/accounting/get_started.html)) | Configuration | Accounting > Lock Dates ([year end](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/year_end.html)) | Settings > General vs Accounting settings |
| ERPNext | Accounting workspace; Accounting Masters > Chart of Accounts ([CoA](https://docs.frappe.io/erpnext/user/manual/en/chart-of-accounts)) | Accounting Masters | Company / Accounts Settings frozen date | Company vs Accounts Settings |
| Akaunting | Dashboard, Items, Sales, Purchases, HR, Banking, Calendar, Reports, Apps ([menu](https://akaunting.com/hc/docs/the-user-interface/navigation-menu/)) | Settings > Categories (with Double-Entry) | none documented | Settings vs Profile ([sidebar](https://akaunting.com/hc/docs/the-user-interface/the-sidebar/)) |

### Pattern

- The top level names the **work** (bank, sales/invoices, purchases/incoming, reports), never the ledger internals. No product puts "Grootboek" or "Journaal" first; e-Boekhouden and Conscribo list it under Overzichten/Boekhouden, beside the reports.
- The **chart of accounts, the financial year and its lock, and bank accounts live in settings** (Moneybird, e-Boekhouden, FreeAgent, Sage, Odoo, Akaunting, Conscribo). QBO and Xero keep the chart of accounts under an Accounting menu.
- **Organisation settings and personal settings are separate everywhere**: the organisation's settings in one menu; the user's profile, language and security under the avatar (Akaunting Settings vs Profile, Odoo General vs user preferences, Moneybird Instellingen vs the account menu).

### Best for non-accountants

Few top-level items named after tasks (Moneybird's seven tabs are the clearest Dutch example), with setup in Instellingen.

## 2. Recording a transaction

### Bank first, documents second, memoriaal last

| Product | Main way in | Where the manual journal sits | What the vendor says about it |
|---|---|---|---|
| Moneybird | Bank tab: link each transaction to an invoice, a "bon" or a category; drop a receipt on a transaction ([link](https://www.moneybird.nl/helpcenter/nl/articles/207583-factuur-of-categorie-koppelen-aan-transactie)); booking rules ([rules](https://www.moneybird.nl/helpcenter/nl/articles/207580-verwerken-van-transacties)) | Inkomend > Toevoegen > "Of doorgaan zonder document" > Memoriaal | "meestal niet nodig" ([memoriaal](https://www.moneybird.nl/helpcenter/nl/articles/207163-een-memoriaalboeking-maken)) |
| Conscribo | Read in the bank (CAMT.053 preferred), process the lines with bank rules ([rules](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/sneller_bankmutaties_verwerken.html/)); crediteureninbox and declaraties into a betaalbatch ([inbox](https://www.conscribo.nl/aan-de-slag/crediteureninbox-en-declaraties-boeken/)) | Financieel > Boekingen > Memoriaal | Manual booking is "zeker niet hoe we aanbevelen" ([routine](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/de_administratie_bijhouden.html/)) |
| e-Boekhouden | Import MT940/CSV; unmatched lines wait in "niet verwerkte afschriftregels" | Boekhouden > Invoeren > Memoriaal, off until switched on in settings | (manual 1.3, 1.4) |
| Rompslomp | Betalingen: "Inboeken" or "Verwerk betaling" ([betalingen](https://rompslomp.nl/support/betalingen/betalingen-inboeken)) | Boekhouding > Nieuwe boeking ([correctie](https://rompslomp.nl/support/boekhouding/correctieboeking-saldo)) | |
| SnelStart Web | Kas en bank: link a payment to an account or invoice ([koppelen](https://kennispleinweb.snelstart.nl/nl/een-grootboekrekening-koppelen-aan-een-betaling)) | Financieel > Beginbalans en Memoriaal ([memoriaal](https://kennispleinweb.snelstart.nl/nl/memoriaalboeking-in-snelstart-web)) | |
| QBO | Bank feed "For review", categorise or match ([feed](https://quickbooks.intuit.com/learn-support/en-us/banking/match-and-categorize-your-downloaded-bank-transactions/00/262536)) | + Create > Journal entry | Avoid journals unless needed; ask your accountant ([JE](https://quickbooks.intuit.com/learn-support/en-uk/help-article/accounting-bookkeeping/create-journal-entry-quickbooks-online/L6Bzy9mT9_GB_en_GB)) |
| FreeAgent | "Explain" each bank transaction; unexplained ones in red ([explain](https://support.freeagent.com/hc/en-gb/articles/115001222524)) | Accounting > Journal Entries; needs full access | Lists ways to avoid a journal ([JE](https://support.freeagent.com/hc/en-gb/articles/115001222304)) |
| Wave | Transactions page, inline "Category" ([categorise](https://support.waveapps.com/hc/en-us/articles/5528552885652)) | Transactions > Add > Add journal entry | Only for activity "that doesn't involve money changing hands" ([JE](https://support.waveapps.com/hc/en-us/articles/360039436812)) |
| Xero | Bank reconciliation, sales and purchases | Accounting > Manual journals | Covers "what bank feeds and invoices miss" ([glossary](https://www.xero.com/my/glossary/journal-entry/)) |
| Sage | Banking | Adjustments > Journals ([journal](https://gb-kb.sage.com/portal/app/portlets/results/viewsolution.jsp?solutionid=222001000100721)) | |
| Odoo | Dashboard journal cards "x to reconcile"; three-pane reconciliation ([reconciliation](https://www.odoo.com/documentation/18.0/applications/finance/accounting/bank/reconciliation.html)) | Miscellaneous journal | |
| ERPNext | Payment Entry for receipts and payments | Journal Entry, for adjustments and accruals ([JE](https://docs.frappe.io/erpnext/user/manual/en/journal-entry)) | |
| Akaunting | Invoices, bills, banking transactions | Banking > Manual Journals ([MJ](https://akaunting.com/hc/docs/double-entry-accounting/creating-a-new-manual-journal/)) | |

**Pattern:** every product makes bank lines and money-in/money-out documents the main entry point. The manual journal is for corrections, accruals, depreciation, opening balances and year-end. It sits under an Accounting/Adjustments/Inkomend menu, sometimes behind a setting (e-Boekhouden) or an access level (FreeAgent, Xero).

### The journal form

| Feature | Seen in | Differences |
|---|---|---|
| Separate **Debit** and **Credit** columns, one side per line | QBO, FreeAgent, Wave, Sage, Moneybird, Exact ("an amount in either Debit or Credit"), ERPNext ("never both on the same row"), Akaunting | Xero stores **signed** amounts in its API ("Debits are positive, credits are negative", [API](https://developer.xero.com/documentation/api/accounting/manualjournals)) but the UI shows a debit or credit amount per line. **e-Boekhouden** uses rekening/tegenrekening and one amount ex btw, with "Regel toevoegen" to split. **Conscribo** shows "Inkomsten/Uitgaven" and "Bij/Af", with debet/credit as an opt-in "Memoriaal weergave" ([boekingsscherm](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/conscribo_boekhouding-financieel_gebruik-in_de_administratie_boeken/het_universele_boekingsscherm.html/)) |
| **Live balance indicator**; save blocked until balanced | FreeAgent: "Difference" red, green at zero. Wave: Save greyed out. Xero: cannot post. QBO, Sage, ERPNext: totals must match. | QBO and Akaunting **prefill the balancing amount** on the next line |
| **Account picker** by number and name | Everywhere accounts carry codes (FreeAgent "Code", Sage "Ledger Account", SnelStart number + description) | |
| **Tax per line** | Xero tax rate, Moneybird btw rate, Sage "Include on VAT Return?", Conscribo btw code (btw lines generated and hidden) | e-Boekhouden amounts "altijd exclusief BTW" |
| **Cost centre per line** | Xero up to 2 tracking categories, QBO class per row, Moneybird project per line, e-Boekhouden kostenplaats, Odoo analytic distribution, ERPNext cost centre (in a row editor) | Sage analysis types do **not** apply to journals ([analysis](https://gb-kb.sage.com/portal/app/portlets/results/viewsolution.jsp?solutionid=240624153051937)) |
| **Attachments** | FreeAgent (upload or saved files), Sage paperclip, Xero up to 10, Akaunting | QBO not verified |
| **Draft vs posted** | Xero, ERPNext (Submit), Odoo, Exact (Open/Processed) | Moneybird, FreeAgent, Wave post on save |
| Bank/control accounts **refused** in a journal | Xero (use a clearing account), FreeAgent (no journals on a bank category); Sage only warns | Moneybird: a memoriaal cannot be linked to a bank transaction |
| Header | Date, description/narration (required in Xero), reference | Conscribo: boekdatum, auto boekstuknummer per period, omschrijving required |

### Best for non-accountants

Conscribo, the one product built for verenigingen, is the closest model: the same balanced transaction underneath, but the default screen speaks **inkomsten/uitgaven** and **bij/af**, with debet/credit as an option for whoever wants it. Moneybird hides debet/credit everywhere except the memoriaal.

## 3. The general ledger and account views

| Product | How users see an account's lines |
|---|---|
| Moneybird | No grootboekkaart menu item. Click a category in a report (resultatenrekening, balans) to see its "specificatie"; full ledger cards only as an export ([doorklikken](https://www.moneybird.nl/helpcenter/nl/articles/223935-doorklikken-van-ene-naar-andere-categorie), [export](https://www.moneybird.nl/helpcenter/nl/articles/207257-boekhouding-exporteren-grootboekkaarten-rgs-brugstaat-en-meer)) |
| e-Boekhouden | Overzichten > Grootboek per account and period, with "cumulatie" (running total); clicking an account in Balans or W&V opens its lines (manual 2.1 to 2.3) |
| Conscribo | "Journaal": one row per booking line, filter by account, configurable columns, magnifier opens the transaction ([journaal](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/conscribo_boekhouding-financieel_gebruik-overzichten_en_rapportages/het_journaal.html/)); Resultaat & Balans expands and compares with begroting or last year ([resultaat](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/conscribo_boekhouding-financieel_gebruik-overzichten_en_rapportages/de_resultaatrekening.html/)) |
| Xero | Drill from Balance Sheet / P&L into the Account Transactions report (forum) |
| QBO | Chart of accounts > "View register" with running balance for balance-sheet accounts; "Run report" for income/expense; a General Ledger report ([register](https://quickbooks.intuit.com/learn-support/en-us/chart-of-accounts/find-and-use-register/00/185827), community) |
| FreeAgent | "Show Transactions" report ("also sometimes called the nominal ledger or general ledger"), reached by clicking any figure in P&L, trial balance or balance sheet ([report](https://support.freeagent.com/hc/en-gb/articles/115001217090)) |
| Wave | Reports > "Account Transactions (General Ledger)": starting and ending balance, filters account/date/contact/tag, click opens the transaction or invoice ([GL](https://support.waveapps.com/hc/en-us/articles/38991118101908)) |
| Sage | Click an underlined balance in Balance Sheet / P&L / Trial Balance to open Nominal Activity ([nominal](https://help.accounting.sage.com/en-gb/accounting/reporting/financial_reports/nominal-activity-run.html)) |
| Odoo | General Ledger report: total per account, expand to lines, ▾ to view the entry ([reporting](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting.html)) |
| ERPNext | General Ledger report: filters for account, party, voucher, cost centre; running "Balance" column; opening and closing rows; voucher number links to the document ([GL](https://docs.frappe.io/erpnext/user/manual/en/general-ledger)) |
| Akaunting | General ledger per account: opening balance, lines, running balance, relation link to the source; opened from Categories, Balance Sheet or Trial Balance ([GL](https://akaunting.com/hc/docs/double-entry-accounting/general-ledger/)) |

**Pattern:** the general ledger is a **report** reached by drill-down: balans or resultatenrekening, then the account's lines with opening balance, running balance and closing balance, then the source entry or document. A second door is the chart of accounts (QBO register, Akaunting). Only e-Boekhouden and Conscribo list it as a menu item, and both sit it under Overzichten beside the reports.

**Best for non-accountants:** start from the balans and the resultatenrekening (what they report to the ALV), click a line to see its mutations with a running balance, click a mutation to see the booking and its document.

## 4. Corrections of posted entries

| Product | Model |
|---|---|
| Moneybird | Editable until a period is locked (padlock); unlock by moving the lock date back ([lock](https://www.moneybird.nl/helpcenter/nl/articles/207253-periodes-vergrendelen)) |
| e-Boekhouden | Edit and delete in Mutaties; the vendor "adviseert echter een mutatie niet te verwijderen, maar deze ongedaan te maken" (manual 2.4) |
| Conscribo | Editable while the period is open; closing after ALV approval; undoing a close needs a backup restore ([periodes](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/werken_met_boekingsperiodes.html/)) |
| Exact Online | Open → Processed; reopening needs a right; "Create reversal entry" on the entry page |
| SnelStart 12 | Can still book in a closed year; a close can be reversed ([afsluiten](https://kennisplein.snelstart.nl/klanten/s/article/starten-met-boekjaar-afsluiten)) |
| Xero | Draft deleted, posted voided; lock dates; auto-reversal shows a link to the original (forum) ([types](https://developer.xero.com/documentation/api/accounting/types)) |
| QBO | "Reverse" creates a swapped entry, same number plus "R", dated the first of next month; delete also exists ([reverse](https://quickbooks.intuit.com/learn-support/en-uk/help-article/journal-entries/reverse-delete-journal-entry-quickbooks-online/L2prlrnkh_GB_en_GB)) |
| FreeAgent | Edit, delete, "Copy" and "Reverse in new journal entries" (today by default); no link shown ([reverse](https://support.freeagent.com/hc/en-gb/articles/4418950214930)) |
| Sage | Reverse creates opposite values on the original date; "Correct Transactions" keeps a history ([reverse](https://gb-kb.sage.com/portal/app/portlets/results/viewsolution.jsp?solutionid=222001000100001), [correct](https://help.sbc.sage.com/en-gb/start/adjustments/correcting-transactions.html)) |
| Wave | Inline edit, no reversal |
| Odoo | Posted entries cancelled, not deleted, once the audit trail is on; reverse wizard with reason and date; credit note number R + original; SHA-256 hash chain ([credit notes](https://www.odoo.com/documentation/18.0/applications/finance/accounting/customer_invoices/credit_notes.html), [inalterability](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/data_inalterability.html)) |
| ERPNext | Immutable ledger: Cancel adds opposite rows, hidden unless "Show Cancelled Entries"; Amend makes a copy "-1" with "Amended From"; Reverse Journal Entry once, linked ([correct](https://docs.frappe.io/erpnext/correct-a-submitted-accounting-entry), [immutable](https://docs.frappe.io/erpnext/immutable-ledger-in-erpnext)) |

**Pattern:** small-business products let you edit until a lock date; ERP products (Odoo, ERPNext) and Exact treat posted entries as immutable and correct by reversal. **The link between the original and its correction is weak in most products** (QBO only an "R" suffix; FreeAgent and Sage none). ERPNext's "Amended From" and Odoo's numbering are the best examples.

**For OpenCash** (immutable, correction by reversal): follow ERPNext and Odoo. One action on a posted booking, "Corrigeren", that creates the tegenboeking and opens a prefilled new booking in one step (ERPNext's Cancel + Amend). Show the link on both bookings ("Gecorrigeerd door #142", "Corrigeert #87") and let the ledger hide reversed pairs by default with a toggle, as ERPNext does.

## 5. Dashboard / home

| Product | Cards and to-dos |
|---|---|
| Moneybird | Saldo, Te ontvangen, Te betalen; below them the number of unprocessed transactions, linking to the Bank tab ([overzicht](https://www.moneybird.nl/helpcenter/nl/articles/752966-de-overzichtspagina-in-moneybird)) |
| SnelStart Web | Net omzet and resultaat ([dashboard](https://kennispleinweb.snelstart.nl/nl/het-financieel-dashboard-in-snelstart-web)) |
| Xero | Net profit/loss, cash in and out, invoices; a Tasks widget with reconciliation and overdue items; drag, show, hide ([navigation](https://www.xero.com/campaign/new-homepage-navigation/)) |
| QBO | Customisable widgets plus an AI Feed |
| Wave | Quick actions, overdue invoices and bills, cash flow, P&L, expense breakdown ([dashboard](https://support.waveapps.com/hc/en-us/articles/48497863638548)) |
| Sage | Cash in, out and balance; invoices current vs overdue; balance per bank ([summary](https://help.accounting.sage.com/en-gb/start/getting-started/start-summary.html)) |
| Odoo | One card per journal with "x to reconcile" |
| Akaunting | Receivables, payables, cash flow, P&L, expenses by category, account balances ([dashboard](https://akaunting.com/hc/docs/the-user-interface/the-company-dashboard/)) |
| Conscribo, e-Boekhouden, Exact | Not verified |

**Pattern:** three to four figures (money in the bank, to receive, to pay, result) and one count of open work that links to where it is done. Moneybird's page is the leanest version and fits the "little text" rule.

## 6. Cost centres, tracking categories, budgets

| Product | Dimension | Limits | Budget |
|---|---|---|---|
| Xero | Tracking categories per line | 2 active, 4 total, ~100 options ([API](https://developer.xero.com/documentation/api/accounting/trackingcategories)) | Per tracking option (Budget Manager, not verified) |
| QBO | Class per row or per transaction; location | Plus/Advanced only ([class](https://quickbooks.intuit.com/learn-support/en-us/help-article/class-list/track-transactions-class/L927QQfNV_US_en_US)) | Budget subdivided by one of class, customer or location ([budgets](https://quickbooks.intuit.com/learn-support/en-us/help-articles/how-to-create-edit-and-manage-budgets/00/239788)) |
| FreeAgent | Tracking groups | 5 groups × 25 labels; P&L per label ([tracking](https://support.freeagent.com/hc/en-gb/articles/38855408402706)) | none |
| Sage | Analysis types | 3; not on journals | none |
| Exact Online | Kostenplaatsen and kostendragers; an account can restrict allowed cost centres; end dates | | Budget vs actual per cost centre (articles listed, not opened) |
| e-Boekhouden | Kostenplaats per boeking, nested levels ([kostenplaatsen](https://www.e-boekhouden.nl/functies/kostenplaatsen)) | | Budgetteren (verenigingen factsheet) |
| SnelStart | Per account: Kostenplaats Nee / Niet verplicht / Verplicht ([kostenplaats](https://kennispleinweb.snelstart.nl/nl/kostenplaats-toevoegen-in-snelstart-web)) | | |
| Moneybird | Projecten, only on P&L categories | | Hours budget only ([projecten](https://www.moneybird.nl/helpcenter/nl/articles/207290-projecten-gebruiken-en-bewerken)) |
| Conscribo | No kostenplaats; sub-accounts per activity | | Begroting per period and P&L account, compared in Resultaat & Balans ([begroting](https://www.conscribo.nl/handleiding/Conscribo_boekhouding/Inrichting_en_beheer/een_begroting_invoeren.html/)) |
| Odoo | Analytic plans; Optional / Mandatory / Unavailable per plan; distribution models prefill ([analytic](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/analytic_accounting.html)) | | Budgeted / Achieved / Committed ([budget](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/budget.html)) |
| ERPNext | Cost Center tree; "Mandatory for Profit and Loss Account" ([dimensions](https://docs.frappe.io/erpnext/accounting-dimensions)) | | Budget per cost centre and account; Stop / Warn / Ignore on overrun ([budgeting](https://docs.frappe.io/erpnext/user/manual/en/budgeting)) |

**Pattern:** the cost centre is a per-line field beside the account, mandatory only on P&L accounts where it is enforced at all (ERPNext, SnelStart "Verplicht", Moneybird projects only on P&L). Budget vs actual is a report column next to the result. OpenCash's rule (every result line carries a commissie, defaulting to Algemeen) matches ERPNext exactly. ERPNext's Warn option matches "people decide, OpenCash reminds".

## 7. Language and terminology

- **Moneybird:** "In Moneybird gebruiken we de term 'Categorieën' in plaats van grootboekrekeningen" ([categorie](https://www.moneybird.nl/helpcenter/nl/articles/207276-categorie-toevoegen)). Debet/credit appears only in the memoriaal. To help users choose a category it asks "verandert dit bedrag je winst of verlies?" and uses bezit, schulden and eigen vermogen ([welke categorie](https://www.moneybird.nl/helpcenter/nl/articles/940982-welke-categorie-kies-je-voor-een-boeking)).
- **Conscribo:** inkomsten/uitgaven and bij/af by default; debet/credit is an opt-in view. Accounts are "rubrieken" such as Contributie, Zaalhuur, Kantineomzet; it advises about 15 accounts ([grootboekrekeningen](https://www.conscribo.nl/aan-de-slag/grootboekrekeningen/)).
- **e-Boekhouden:** classic terms (mutatie, grootboekrekening, tegenrekening, memoriaal), with plain entry types "Geld ontvangen / Geld uitgegeven".
- **SnelStart:** explains a grootboekrekening as "een soort mapje" ([gebruik](https://kennisplein.snelstart.nl/snelstartpolaris/het-gebruik-van-grootboekrekeningen)).
- **FreeAgent:** "explain" a transaction; "accounting categories" ("your accountant might also call these nominal accounts"); a glossary for non-accountants ([glossary](https://support.freeagent.com/hc/en-gb/articles/15711433985810)).
- **QBO, Wave:** "Categorize", "For review", "match"; debit/credit only on the journal form.
- **Intuit Content Design:** describe the term simply first, then name it: "Here's a list of your tax categories. Accountants call this a chart of accounts." ([money terms](https://contentdesign.intuit.com/talking-to-customers/money-terms/)).
- **Nielsen Norman Group:** experts also want short text; put explanations for secondary readers in a separate layer ([plain language](https://www.nngroup.com/articles/plain-language-experts/)). This supports OpenCash's tooltip rule.

**Pattern:** every product for non-accountants hides debit/credit outside the journal form and calls accounts "categories" or names them by their purpose.

## 8. Balans, activa/passiva and baten/lasten: what verenigingen use

### (a) How Dutch products group accounts and reports

- **Moneybird:** every category belongs to the Resultatenrekening (Omzet, Kosten van de omzet, Kosten, Overige inkomsten en uitgaven) or the Balans (Vaste activa, Vlottende activa, Eigen vermogen, Voorzieningen, Langlopende schulden, Kortlopende schulden); every category carries an RGS code ([welke categorie](https://www.moneybird.nl/helpcenter/nl/articles/940982-welke-categorie-kies-je-voor-een-boeking), [grootboekschema](https://www.moneybird.nl/helpcenter/nl/articles/207279-grootboekschema-wijzigen)). Reports: Resultatenrekening, Balans, Kolommenbalans, … ([rapporten](https://www.moneybird.nl/helpcenter/nl/articles/207260-rapporten)).
- **e-Boekhouden:** each account has a category (Balans or Winst & verlies) and optional user-defined Rekeninggroepen; reports Balans and Winst & Verlies (manual 2.5.3). Full category list not verified.
- **SnelStart:** each account is type Balans or Verlies & Winst, plus a "functie" code that drives btw and reports; RGS mapping by the accountant ([grootboekrekeningen](https://kennispleinweb.snelstart.nl/nl/grootboekrekeningen-beheren-in-snelstart-web)). Report "Overzicht balans en resultaat (gerubriceerd)".
- **Conscribo:** two kinds, resultatenrekening and balansrekening; numbering 0 to 9 by rubriek (0 vaste activa/passiva, 1 bank, kas, debiteuren, crediteuren, 4 kosten, 8 inkomsten). Reports "Resultaat" and "Balans"; the balans page explains activa = bezittingen, passiva = eigen vermogen plus schulden ([balans](https://www.conscribo.nl/aan-de-slag/de-balans-activa-en-passiva/), [resultaat](https://www.conscribo.nl/aan-de-slag/het-resultaat/)). Starting balances are entered with a side, Activa or Passiva ([beginbalans](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-inrichting_en_beheer/het_inrichten_van_de_balans.html/)). No "staat van baten en lasten" or "exploitatierekening" on the pages read.
- **Exact Online:** not verified.
- **International:** Wave's chart of accounts has tabs Assets, Liabilities & Credit Cards, Income, Expense, Equity; FreeAgent's has income, admin expenses, cost of sales, assets, liabilities, equity.

**Pattern:** every product splits the chart of accounts into **balans** and **resultaat**, then groups by kind. The kinds follow the balans layout (vaste/vlottende activa, eigen vermogen, voorzieningen, schulden) and the result layout (opbrengsten/omzet, kosten). RGS or the decimal rubriek drives the grouping in the Dutch products.

### (b) Terms in the law and in verenigingen's own documents

- **The law:** BW 2:10 lid 2 obliges the bestuur to make "de balans en de staat van baten en lasten" within six months; BW 2:48 lid 1: the bestuur "legt de balans en de staat van baten en lasten met een toelichting ter goedkeuring aan de vergadering over" (vendored text, `docs/specs/wetten-overheid/BWBR0003045_2026-07-01_0.xml`).
- **KVK** (for bestuurders of a vereniging): "In het financieel overzicht moeten de bezittingen, schulden, inkomsten en uitgaven staan" and "De penningmeester gaat over het geld: die controleert wat er binnenkomt en uitgaat" ([KVK](https://www.kvk.nl/wetten-en-regels/bestuurder-van-een-vereniging-dit-zijn-de-regels-en-taken/)).
- **Ondernemersplein (overheid):** "Een financieel overzicht of jaarverslag. Hierin zet u alle inkomsten en uitgaven van de vereniging" ([ondernemersplein](https://ondernemersplein.overheid.nl/bedrijfsvoering/rechtsvormen-en-organisatie/de-vereniging/)).
- **ABN AMRO** (search snippet only, page returned 503): the staat van baten en lasten is often called "resultatenrekening" or "exploitatierekening"; an overzicht van ontvangsten en uitgaven does not meet the legal requirement ([ABN AMRO](https://www.abnamro.nl/nl/zakelijk/speciaal-voor/verenigingen-en-stichtingen/jaarrekening.html)).
- **A student-association example:** the Overleg Studieverenigingen of the University of Twente, financieel jaarverslag 2014-2015, has a "Balans per 31-07-2015" in two columns "Activa | Passiva" (Debiteuren, Nog te ontvangen bedragen, Voorraad; Algemene reserve, named reserves, Reserveringen), then a "Resultatenrekening" with an explanation of deviations from the "begroting", and "Onvoorziene lasten" and "Onvoorziene baten" lines ([OS UT](https://os.utwente.nl/wp-content/uploads/2015/05/20150802-Financieel-jaarverslag-2014-2015.pdf)); a separate kascommissie letter goes with it ([kascobrief](https://os.utwente.nl/wp-content/uploads/2015/05/20150805-OS-kascobrief-2014-2015.pdf)).
- **Sportvisserij Nederland** (infobladen for verenigingen): a jaarrekening with an exploitatie and a kascommissie that judges "balans en exploitatierekening" ([IB 43](https://sportvisserijnederland.nl/files/ib_43_2024_jaarrekening-pdf_8573.pdf), [IB 44](https://sportvisserijnederland.nl/files/ib_44_2024_kascommissie-pdf_8574.pdf)).
- **OpenCash's own study** of 11 jaarverslagen is recorded in `docs/ARCHITECTURE.md` 4.8; the default chart follows the categorial layout.

No studievereniging-specific penningmeester handbook from a university or the LSVb turned up in the searches.

**Finding:** verenigingen use three vocabularies side by side. The law says balans and staat van baten en lasten. Their own documents say balans (activa/passiva), and resultatenrekening or exploitatie(rekening), with begroting vs realisatie. Government guidance for laypeople says bezittingen, schulden, inkomsten en uitgaven.

### (c) Should the screens use these terms?

Yes, with a split by audience:

- **Reports and the chart of accounts:** use the terms the penningmeester puts in front of the ALV and the kascommissie. Group the rekeningschema under **Balans** (Activa, Passiva) and **Baten en lasten** (Baten, Lasten), each with its rubrieken from RGS. Title the result report "Staat van baten en lasten" (the legal name, which the printed jaarstukken must carry) and accept that users say exploitatie; a tooltip can name it. Put **begroting** and **realisatie** columns side by side in that report, since that is what the UT example and Conscribo do.
- **Everyday screens** (an account's ledger, the money-in/money-out form): use the plain KVK words. An account view can show its kind as "Bezitting", "Schuld", "Eigen vermogen", "Baten" or "Lasten" in a badge, and a balance as a positive number with that word instead of a debit/credit sign. Moneybird's "verandert dit bedrag je resultaat?" is the model for helping users pick the right account.
- **Avoid "Winst en verlies"** for a vereniging: it has no profit motive, and the law and the documents of verenigingen do not use it. Avoid "Inkomsten en uitgaven" as a report title: per ABN AMRO it suggests a cash overview, which the law does not accept.

---

## 9. Recommendation for OpenCash

### Navigation (shadcn sidebar-07)

Name sections after the work, put setup in settings, keep the ledger behind the reports.

```
Overzicht            home: 3 figures and the to-do counts
Boekingen            list of all bookings (the journal), with "Nieuw" (split button)
  Te verwerken       pilot: bank lines from camt.053 upload (badge with count)
Declaraties          when built; members' claims to approve and pay
Rapporten
  Balans
  Staat van baten en lasten   (with begroting vs realisatie)
  Commissies          budget vs realisatie per commissie
  Btw                 when the vereniging is btw-plichtig
Instellingen         (organisation)
  Vereniging, Boekjaren, Rekeningschema, Commissies en budgetten,
  Bank- en kasrekeningen, Gebruikers en rollen, Koppelingen
(avatar menu)        Profiel, taal, passkeys, uitloggen
```

- **No "Grootboek" item in the sidebar.** The ledger of an account opens by clicking an account in Balans, Staat van baten en lasten or Rekeningschema, at a stable URL (`/rekeningen/{id}`), so it can be bookmarked. This is what Moneybird, FreeAgent, Sage, Xero and Wave do. If the owner wants a direct door, put a "Rekening openen" search (the account combobox) at the top of the Rapporten section, not a separate menu page.
- **Rekeningschema, Boekjaren and Bank- en kasrekeningen go under Instellingen**, as in Moneybird, e-Boekhouden, FreeAgent and Odoo.
- **Personal settings under the avatar**, apart from the organisation's.

### The booking flow

1. **Two front doors, one journal entry.** "Nieuw" offers **Geld uit**, **Geld in** and **Memoriaal**.
   - *Geld uit / Geld in* is the non-accountant's form: date, bank or kas account (Betaald van / Ontvangen op), then one or more lines with category (the account combobox, filtered to Lasten for geld uit, Baten for geld in), commissie, btw code when btw-plichtig, amount, and a document. OpenCash writes the balancing bank or kas line itself. This is the form Conscribo, Moneybird and FreeAgent put first, and it is what the pilot's "Te verwerken" bank lines will open prefilled, so the form is built once and reused.
   - *Memoriaal* is the expert form for corrections, accruals, depreciation, opening balances, the resultaatbestemming and year-end. Keep it, but behind the split button, as Moneybird and e-Boekhouden do.
2. **The memoriaal form** follows the industry standard in every detail:
   - Header: date, omschrijving (required), boekstuk/document upload.
   - Lines in a data table: Rekening (combobox searching number and name, showing "1100 Bank"), Omschrijving (optional), Commissie (shown and required only for a baten/lasten account, default Algemeen), Btw (only when btw-plichtig), **Debet** and **Credit** as two columns. Two columns are the norm in QBO, FreeAgent, Wave, Sage, Moneybird, Exact, ERPNext and Akaunting; a signed amount is only Xero's API. Store signed cents underneath (as #123 does) and show two columns.
   - A footer row with the debet and credit totals and the **Verschil**, red until zero, green at zero (FreeAgent); the Boeken button is disabled until it balances (Wave).
   - Prefill the balancing amount on a new line (QBO, Akaunting).
   - One-line hint via tooltip only, per `ui-less-text.md`.
3. **Draft or not:** a booking posts on Boeken. A draft state is only needed if a reviewer must approve (Xero, ERPNext); that is a requirement question for the owner, not an engineering default.
4. **Bank and kas lines in a memoriaal:** Xero refuses them and asks for a clearing account. OpenCash has no bank import in the core, so it must allow them now; in the pilot, decide whether a memoriaal on the bank should warn when a bank line exists for it (owner question).

### The ledger view (an account's page)

- Header: number, name, kind badge (Bezitting, Schuld, Eigen vermogen, Baten, Lasten), the boekjaar selector, and the saldo as a positive number with its kind.
- Data table: Datum, Boeking # (link), Omschrijving, Commissie, Debet, Credit, **Saldo** (running). First row "Beginsaldo", last row "Eindsaldo" (Wave, ERPNext, Akaunting).
- Filters: period within the boekjaar, commissie, and a toggle "Gecorrigeerde boekingen tonen", off by default so reversed pairs do not clutter the view (ERPNext "Show Cancelled Entries").
- Click a line to open the booking in a side sheet with its document beside it (ARCHITECTURE 4.10 already asks for the document in the browser next to the booking).
- The same table component serves the Boekingen list (all lines, filterable by account, as Conscribo's Journaal does), so the code stays small.

### Corrections

- On a posted booking: one **Corrigeren** action that posts the tegenboeking and opens a new prefilled booking to fix (ERPNext Cancel + Amend in one step), plus **Tegenboeken** alone. Ask for a reason, which goes into the audit log (Odoo asks for a reason; Conscribo: "Vermeld altijd kort waaróm").
- Show the link on both sides: "Gecorrigeerd door #142" on the original, "Corrigeert #87" on the correction. Most products do this badly (QBO "R" suffix, FreeAgent and Sage nothing), so this is a place to do better than the market.

### Home

Three figures: **Saldo bank en kas**, **Resultaat dit boekjaar** (baten minus lasten), and **Budget commissies** (spent vs begroot). Below them, to-do counts that link to the work: "12 bankregels te verwerken" (pilot), "3 declaraties te beoordelen", "2 documenten zonder boeking". This is Moneybird's layout plus Xero's Tasks widget, with no explanatory text.

### Why this pattern

- It is the industry norm, Dutch and international: bank and money-in/money-out first, memoriaal second, ledger by drill-down.
- Conscribo, the product built for verenigingen, already proves the vocabulary works for penningmeesters (inkomsten/uitgaven, bij/af, debet/credit optional).
- It keeps the double-entry core untouched: both forms write the same balanced, immutable booking, and the commissie rule stays enforced per line.
- It needs no extra components: sidebar-07, data tables, a combobox, a sheet and a split button.

## Questions for the owner (requirements, not engineering)

1. Should the core ship the Geld in / Geld uit form beside the memoriaal, or only the memoriaal until bank import in the pilot?
2. Does a booking need a draft and an approval step (a second bestuurslid or the kascommissie), or does it post at once?
3. Title of the result report in the UI: "Staat van baten en lasten" (legal) or "Exploitatie" (common usage), with the other in a tooltip?
4. Should a memoriaal on a bank or kas account warn once bank import exists?
