<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Booking and ledger screens: what the industry does

Research date 2026-12-16, with every load-bearing claim re-checked against its source the same day. This file is the evidence behind OpenCash's booking screens. `docs/ARCHITECTURE.md` records the decisions: 4.12 the booking forms, concepts, corrections, Kopiëren, the beginbalans and the kasopname; 4.10 the document archive; 4.1 search under encryption; 4.5 the kascommissie role.

Sources are official help centres, product pages and API docs unless marked **3P** (third party) or **forum** (the vendor's own user forum). Pages were fetched with a neutral user agent (`opencash-check`); a quote is the excerpt the fetch reported.

**Sources that could not be read:**

- **Xero Central** (central.xero.com): every article redirects to a login. Xero facts come from xero.com guides, developer.xero.com and productideas.xero.com (forum).
- **Twinfield**: no public help found; wolterskluwer.com returned 403. **Davilex**: only manual PDFs, not read.
- **e-Boekhouden.nl**: the most complete public source is the 2021 manual (v1.1); the current screens may differ.
- **Exact Online**: the ledger view, dashboard and terminology were not verified.
- **FreeAgent** and **Wave**: their Zendesk centres refuse bots; the articles were read through the public Zendesk JSON API (`/api/v2/help_center/articles/<id>.json`).
- **ABN AMRO** and **Rabobank** vereniging pages returned 503 and 403; their content is known from search snippets only.

## Findings in brief

1. **The manual journal is a secondary path in every product checked, and the vendor says so.** Every product leads with the bank: imported lines are processed one by one and linked to an invoice, a receipt, a declaratie or an account. The memoriaal is for corrections, accruals, depreciation and the year-end.
2. **The general ledger is a named report in most products.** e-Boekhouden, Conscribo, FreeAgent, Wave, Akaunting, Odoo and ERPNext list it in the reports menu, and most also open it by drill-down from the balans or the result. Only Moneybird lacks it, and Moneybird's own help admits its drill-down cannot move between categories and points to an export.
3. **Products for non-accountants hide debit and credit on forms, not in ledger lists.** Conscribo's forms speak inkomsten/uitgaven and bij/af, and its Journaal still shows a debit/credit "kant" column.
4. **The link between a posted entry and its correction is weak in most products.** QBO adds an "R" suffix; FreeAgent and Sage show nothing.
5. **The kascommissie is a user and works per grootboekrekening** against a saldibalans, with the document behind each mutation (section 9).

## 1. Navigation

| Product | Top level (as documented) | Chart of accounts | Financial year / lock | Settings |
|---|---|---|---|---|
| Moneybird | Overzicht, Facturen, Inkomend, Bank, Rapporten, Projecten, Instellingen | Instellingen > Boekhouding > Categorieën | Instellingen > Boekhouding > Periode vergrendelen | Bedrijf, Facturen en offertes, Boekhouding, Bank, Administratie, Koppelingen ([settings](https://www.moneybird.nl/helpcenter/nl/articles/769803-nieuwe-indeling-van-de-instellingen)) |
| e-Boekhouden (2021) | Boekhouden > Invoeren (Facturen, Afschrift/bonnetjes, Memoriaal, Importeren); Overzichten (Balans, Winst & Verlies, Grootboek, Mutaties, Open posten); Aangiftes; Kostenplaatsen; Beheer | Beheer > Inrichting > Grootboekrekeningen | Boekingsperiodes afsluiten en heropenen | Beheer > Inrichting ([manual](https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf)) |
| SnelStart Web | Verkopen, Inkopen, Artikelen, Kas en Bank, Financieel (with Beginbalans en Memoriaal, Jaarafsluiting), Administratiebeheer, Overig; Grootboekrekeningen only as an extra function ([features](https://kennispleinweb.snelstart.nl/nl/functionaliteiten-in-snelstart-web)) | Grootboekrekeningen | Financieel > Jaarafsluiting | |
| Conscribo | Transacties, Boekhouden/Financieel (Boekingen, Journaal, Overzichten: Resultaat & Balans, Begroting), Instellingen (Boekingsperiode, Financiële instellingen) | Instellingen | Boekingsperiodes | Instellingen |
| Rompslomp | Betalingen, Boekhouding, Instellingen | Boekhouding | "Boekhouding op slot zetten" ([lock](https://rompslomp.nl/support/boekhouding/boekjaar-afsluiten)) | Instellingen |
| Xero | Home, Sales, Purchases, Tax, Reporting, Accounting, Payroll, Contacts, Projects ([navigation](https://www.xero.com/campaign/new-homepage-navigation/)) | Accounting menu (not verified) | Period lock and end-of-year lock dates ([API](https://developer.xero.com/documentation/api/accounting/organisation)) | Organisation menu |
| QuickBooks Online | + Create, Bookmarks, Home, Feed, Reports, All apps ([nav](https://quickbooks.intuit.com/learn-support/en-uk/help-article/bookkeeping-processes/understand-navigation-menu-quickbooks-intuit/L310NeoHY_GB_en_GB)) | All apps > Accounting > Chart of accounts | Settings > Advanced > "Close the books" ([closing](https://quickbooks.intuit.com/learn-support/en-us/help-article/customer-company-settings/edit-closed-books/L76xHuaZ5_US_en_US)) | Gear menu |
| FreeAgent | Overview, Work, Banking, Accounting; Settings drop-down | Settings > Accounting Categories ([categories](https://support.freeagent.com/hc/en-gb/articles/115001224064)) | Settings > Account Locking ([locking](https://support.freeagent.com/hc/en-gb/articles/115001222324)) | Top-right Settings |
| Wave | Dashboard, Accounting (Transactions, Chart of Accounts), Reports, Payroll ([dashboard](https://support.waveapps.com/hc/en-us/articles/48497863638548)) | Accounting > Chart of Accounts | none found | Settings |
| Sage Accounting | Summary, Banking, Adjustments, Reporting, … (not verified in full) | Settings > Business settings > Chart of Accounts | Year End Lockdown date | Settings |
| Odoo | Dashboard, Customers, Vendors, Accounting, Reporting, Configuration ([get started](https://www.odoo.com/documentation/18.0/applications/finance/accounting/get_started.html)) | Configuration | Accounting > Lock Dates ([year end](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/year_end.html)) | General vs Accounting settings |
| ERPNext | Accounting workspace; Accounting Masters > Chart of Accounts ([CoA](https://docs.frappe.io/erpnext/user/manual/en/chart-of-accounts)) | Accounting Masters | Frozen date in Accounts Settings | Company vs Accounts Settings |
| Akaunting | Dashboard, Items, Sales, Purchases, HR, Banking, Calendar, Reports, Apps ([menu](https://akaunting.com/hc/docs/the-user-interface/navigation-menu/)) | Settings > Categories (with Double-Entry) | none documented | Settings vs Profile ([sidebar](https://akaunting.com/hc/docs/the-user-interface/the-sidebar/)) |

- The top level names the work (bank, sales, purchases, reports). Moneybird's seven tabs are the clearest Dutch example.
- The chart of accounts, the lock and the bank accounts live in settings in most products; QBO and Xero keep the chart under an Accounting menu.
- Organisation settings and personal settings are separate everywhere (Akaunting Settings vs Profile, Odoo General vs user preferences, Moneybird Instellingen vs the account menu).
- The year-end is work, not setup, in SnelStart: Jaarafsluiting sits under Financieel next to the memoriaal.

## 2. Recording a transaction

### Bank first, documents second, memoriaal last

| Product | Main way in | Where the manual journal sits | What the vendor says |
|---|---|---|---|
| Moneybird | Bank tab: link each transaction to an invoice, a bon or a category ([link](https://www.moneybird.nl/helpcenter/nl/articles/207583-factuur-of-categorie-koppelen-aan-transactie)); booking rules ([rules](https://www.moneybird.nl/helpcenter/nl/articles/207580-verwerken-van-transacties)) | Inkomend > Toevoegen > "Of doorgaan zonder document" > Memoriaal | "Dat is meestal niet nodig, want Moneybird doet dit op de meeste plekken automatisch voor je" ([memoriaal](https://www.moneybird.nl/helpcenter/nl/articles/207163-een-memoriaalboeking-maken)) |
| Conscribo | Read in the bank (CAMT.053 preferred), process lines with bank rules ([rules](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/sneller_bankmutaties_verwerken.html/)); crediteureninbox and declaraties ([inbox](https://www.conscribo.nl/aan-de-slag/crediteureninbox-en-declaraties-boeken/)) | Financieel > Boekingen > Memoriaal | Typing bank transactions in by hand instead of importing them is "zeker niet hoe we aanbevelen", "(tenzij het echt niet anders kan)" ([routine](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/de_administratie_bijhouden.html/)) |
| e-Boekhouden | Import MT940/CSV; unmatched lines wait in "niet verwerkte afschriftregels"; "Geld ontvangen / Geld uitgegeven" is a manual entry on any "betaalmiddel" (manual 1.2.2) | Boekhouden > Invoeren > Memoriaal, off until switched on (manual 1.3) | |
| Rompslomp | Betalingen: "Inboeken" or "Verwerk betaling" ([betalingen](https://rompslomp.nl/support/betalingen/betalingen-inboeken)) | Boekhouding > Nieuwe boeking ([correctie](https://rompslomp.nl/support/boekhouding/correctieboeking-saldo)) | |
| SnelStart Web | Kas en bank: link a payment to an account or invoice ([koppelen](https://kennispleinweb.snelstart.nl/nl/een-grootboekrekening-koppelen-aan-een-betaling)) | Financieel > Beginbalans en Memoriaal ([memoriaal](https://kennispleinweb.snelstart.nl/nl/memoriaalboeking-in-snelstart-web)) | |
| QBO | Bank feed "For review", categorise or match ([feed](https://quickbooks.intuit.com/learn-support/en-us/banking/match-and-categorize-your-downloaded-bank-transactions/00/262536)) | + Create > Journal entry | "If you're not certain, consult your accountant to avoid errors" ([JE](https://quickbooks.intuit.com/learn-support/en-uk/help-article/accounting-bookkeeping/create-journal-entry-quickbooks-online/L6Bzy9mT9_GB_en_GB)) |
| FreeAgent | "Explain" each bank transaction; unexplained ones in red ([explain](https://support.freeagent.com/hc/en-gb/articles/115001222524)) | Accounting > Journal Entries; needs full access | Lists ways to avoid a journal ([JE](https://support.freeagent.com/hc/en-gb/articles/115001222304)) |
| Wave | Transactions page, inline "Category" ([categorise](https://support.waveapps.com/hc/en-us/articles/5528552885652)) | Transactions > Add > Add journal entry | Only for activity "that doesn't involve money changing hands" ([JE](https://support.waveapps.com/hc/en-us/articles/360039436812)) |
| Xero | Bank reconciliation, sales and purchases | Accounting > Manual journals | Covers "what bank feeds and invoices miss", cash payments among them ([glossary](https://www.xero.com/my/glossary/journal-entry/)) |
| Sage | Banking | Adjustments > Journals ([journal](https://gb-kb.sage.com/portal/app/portlets/results/viewsolution.jsp?solutionid=222001000100721)) | |
| Odoo | Journal cards "x to reconcile"; three-pane reconciliation ([reconciliation](https://www.odoo.com/documentation/18.0/applications/finance/accounting/bank/reconciliation.html)) | Miscellaneous journal | |
| ERPNext | Payment Entry | Journal Entry, for adjustments and accruals ([JE](https://docs.frappe.io/erpnext/user/manual/en/journal-entry)) | |
| Akaunting | Invoices, bills, banking transactions | Banking > Manual Journals ([MJ](https://akaunting.com/hc/docs/double-entry-accounting/creating-a-new-manual-journal/)) | |

The manual journal sits under an Accounting, Adjustments or Inkomend menu, sometimes behind a setting (e-Boekhouden) or an access level (FreeAgent, Xero).

Conscribo's warning is about typing in bank lines that an import would bring. e-Boekhouden's "Geld ontvangen / Geld uitgegeven" shows that a manual money-in/money-out form works with no bank import at all. For the kas it is the permanent path: cash never arrives by camt.053. Hand-typed bank bookings will later meet imported lines for the same payment, so they need matching.

### The journal form

| Feature | Seen in | Differences |
|---|---|---|
| Separate **Debit** and **Credit** columns, one side per line | QBO, FreeAgent, Wave, Sage, Moneybird ("een debet of credit bedrag"), Exact, ERPNext ("never both on the same row"), Akaunting | Xero's API stores signed amounts ("Debits are positive, credits are negative", [API](https://developer.xero.com/documentation/api/accounting/manualjournals)) but its UI shows a side per line. e-Boekhouden uses rekening/tegenrekening and one amount ex btw. Conscribo shows "Inkomsten/Uitgaven" and "Bij/Af", with debet/credit as an opt-in "Memoriaal weergave" ([boekingsscherm](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/conscribo_boekhouding-financieel_gebruik-in_de_administratie_boeken/het_universele_boekingsscherm.html/)); manual btw lines need that view |
| Balance indicator; save blocked until balanced | FreeAgent "Difference" red, green at zero; Wave greys out Save; Xero cannot post; QBO, Sage, ERPNext require matching totals | QBO "may" prefill the balancing amount, Akaunting does |
| Account picker by number and name | FreeAgent "Code", Sage "Ledger Account", SnelStart number plus description | |
| Tax per line | Xero, Moneybird, Sage "Include on VAT Return?", Conscribo (btw lines generated and hidden) | e-Boekhouden amounts "altijd exclusief BTW" |
| Cost centre per line | Xero tracking, QBO class, Moneybird project, e-Boekhouden kostenplaats, Odoo analytic distribution, ERPNext cost centre | Sage analysis types do not apply to journals ([analysis](https://gb-kb.sage.com/portal/app/portlets/results/viewsolution.jsp?solutionid=240624153051937)) |
| Attachments | FreeAgent (upload or saved files from the mobile app), Sage, Xero up to 10, Akaunting | QBO not verified |
| Draft vs posted | Xero, ERPNext (Submit), Odoo, Exact (Open/Processed) | Moneybird, FreeAgent and Wave post on save |
| Bank accounts refused in a journal | Xero (use a clearing account), FreeAgent (no journals on a bank category); Sage only warns | Moneybird: a memoriaal cannot be linked to a bank transaction |
| Header | Date, description (required in Xero), reference | Conscribo: boekdatum, boekstuknummer per period, omschrijving required, and "Vermeld altijd kort waaróm", for which the kascommissie will thank you ([memoriaal](https://www.conscribo.nl/aan-de-slag/memoriaal-boeking/)) |

**Documents start bookings.** e-Boekhouden's "Invoeren als mutatie" opens a split screen with the entry form on the left and the uploaded document on the right (manual 5.3.3). Moneybird takes receipts by phone app, by e-mail address or by upload ([purchase invoices](https://www.moneybird.com/features/purchase-invoices/)); Conscribo creates a booking from a forwarded invoice in its crediteureninbox.

**Copying.** FreeAgent offers recurring journals and "Copy to new journal entries" ([copy](https://support.freeagent.com/hc/en-gb/articles/4418950214930)).

## 3. The general ledger and account views

| Product | How users see an account's lines |
|---|---|
| Moneybird | No ledger item. Click a category in a report to see its "specificatie"; moving from one category to the next is not directly possible, so the help advises a new tab per category and the export for a full overview ([doorklikken](https://www.moneybird.nl/helpcenter/nl/articles/223935-doorklikken-van-ene-naar-andere-categorie)). Grootboekkaarten and a kolommenbalans only as an export per boekjaar ([export](https://www.moneybird.nl/helpcenter/nl/articles/207257-boekhouding-exporteren-grootboekkaarten-rgs-brugstaat-en-meer), [rapporten](https://www.moneybird.nl/helpcenter/nl/articles/207260-rapporten)) |
| e-Boekhouden | Overzichten > Grootboek per account and period, with "cumulatie" (running total); clicking an account in Balans or W&V opens its lines (manual 2.1 to 2.3) |
| Conscribo | Boekhouden > Journaal: one row per booking line, filter by account, a "kant" column by default, magnifier opens the transaction ([journaal](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/conscribo_boekhouding-financieel_gebruik-overzichten_en_rapportages/het_journaal.html/)); Resultaat & Balans expands and compares with begroting or last year ([resultaat](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/conscribo_boekhouding-financieel_gebruik-overzichten_en_rapportages/de_resultaatrekening.html/)) |
| Xero | Drill from Balance Sheet or P&L into Account Transactions (forum) |
| QBO | Chart of accounts > "View register" with running balance; a General Ledger report ([register](https://quickbooks.intuit.com/learn-support/en-us/chart-of-accounts/find-and-use-register/00/185827)) |
| FreeAgent | Accounting > Reports > "Show Transactions" in the Detailed section ("also sometimes called the nominal ledger or general ledger"), also reached by clicking a figure in P&L, trial balance or balance sheet ([report](https://support.freeagent.com/hc/en-gb/articles/115001217090)) |
| Wave | Reports > "Account Transactions (General Ledger)": starting and ending balance, filters, click opens the transaction ([GL](https://support.waveapps.com/hc/en-us/articles/38991118101908)) |
| Sage | Click a balance in Balance Sheet, P&L or Trial Balance to open Nominal Activity ([nominal](https://help.accounting.sage.com/en-gb/accounting/reporting/financial_reports/nominal-activity-run.html)) |
| Odoo | General Ledger report: total per account, expand to lines ([reporting](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting.html)) |
| ERPNext | General Ledger report: filters for account, party, voucher, cost centre; running balance; opening and closing rows ([GL](https://docs.frappe.io/erpnext/user/manual/en/general-ledger)) |
| Akaunting | Reports > Accounting > General Ledger: opening balance, lines, running balance; also opened from Categories, Balance Sheet or Trial Balance ([GL](https://akaunting.com/hc/docs/double-entry-accounting/general-ledger/)) |

The ledger shows an account's lines with opening balance, running balance and closing balance, and each line opens its entry or document. Most products offer it both as a named report and by drill-down from the balans or the result.

## 4. Corrections of posted entries

| Product | Model |
|---|---|
| Moneybird | Editable until a period is locked; unlock by moving the lock date back, after "overleg eerst met je adviseur of accountant" ([lock](https://www.moneybird.nl/helpcenter/nl/articles/207253-periodes-vergrendelen)) |
| e-Boekhouden | Edit and delete in Mutaties; the vendor "adviseert echter een mutatie niet te verwijderen, maar deze ongedaan te maken" (manual 2.4) |
| Exact Online | Open, then Processed; reopening needs a right; "Create reversal entry" on the entry page |
| SnelStart 12 | Can still book in a closed year; a close can be reversed ([afsluiten](https://kennisplein.snelstart.nl/klanten/s/article/starten-met-boekjaar-afsluiten)) |
| Xero | Draft deleted, posted voided; lock dates; auto-reversal shows a link to the original (forum) ([types](https://developer.xero.com/documentation/api/accounting/types)) |
| QBO | "Reverse" creates a swapped entry, same number plus "R", dated the first of next month; no other link ([reverse](https://quickbooks.intuit.com/learn-support/en-uk/help-article/journal-entries/reverse-delete-journal-entry-quickbooks-online/L2prlrnkh_GB_en_GB)) |
| FreeAgent | Edit, delete, "Copy" and "Reverse in new journal entries", dated today by default; no link shown, and "the attachment won't be added to the newly copied or reversed journals" ([reverse](https://support.freeagent.com/hc/en-gb/articles/4418950214930)) |
| Sage | Reverse creates opposite values on the original date; the user is told to edit the reference by hand to mark it ([reverse](https://gb-kb.sage.com/portal/app/portlets/results/viewsolution.jsp?solutionid=222001000100001)); "Correct Transactions" keeps a history ([correct](https://help.sbc.sage.com/en-gb/start/adjustments/correcting-transactions.html)) |
| Wave | Inline edit, no reversal |
| Odoo | Reverse wizard with reason and date; credit note number R plus the original ([credit notes](https://www.odoo.com/documentation/18.0/applications/finance/accounting/customer_invoices/credit_notes.html)); a hash chain and a "Data Inalterability Check Report" for auditors ([inalterability](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/data_inalterability.html)) |
| ERPNext | Cancel, Amend (a draft copy with suffix "-1") and Reverse Journal Entry (once, amounts not editable); with "Show Cancelled Entries" off, cancelled documents do not appear in the GL view ([correct](https://docs.frappe.io/erpnext/correct-a-submitted-accounting-entry), [immutable](https://docs.frappe.io/erpnext/immutable-ledger-in-erpnext)) |

Small-business products edit until a lock date; ERP products and Exact correct by reversal. ERPNext's Cancel removes a document from the GL view and its Amend is an unposted draft, so neither matches a posted, immutable reversal. A correction posted as "reversal now, new entry in a second step" leaves the original undone when the user abandons the second step. Date rules differ: QBO the first of next month, Sage the original date, FreeAgent today.

## 5. Home

| Product | Cards and to-dos |
|---|---|
| Moneybird | Saldo, Te ontvangen, Te betalen; below them the number of unprocessed transactions, linking to the Bank tab ([overzicht](https://www.moneybird.nl/helpcenter/nl/articles/752966-de-overzichtspagina-in-moneybird)) |
| SnelStart Web | Net omzet and resultaat ([dashboard](https://kennispleinweb.snelstart.nl/nl/het-financieel-dashboard-in-snelstart-web)) |
| Xero | Net profit/loss, cash in and out, invoices; a Tasks widget with reconciliation and overdue items |
| Wave | Quick actions, overdue invoices and bills, cash flow, P&L, expense breakdown |
| Sage | Cash in, out and balance; invoices current vs overdue; balance per bank ([summary](https://help.accounting.sage.com/en-gb/start/getting-started/start-summary.html)) |
| Odoo | One card per journal with "x to reconcile" |
| Akaunting | Receivables, payables, cash flow, P&L, expenses by category, account balances ([dashboard](https://akaunting.com/hc/docs/the-user-interface/the-company-dashboard/)) |

Three or four figures (bank, to receive, to pay, result) and a count of open work that links to where it is done.

## 6. Cost centres and budgets

| Product | Dimension | Budget |
|---|---|---|
| Xero | Up to 2 active tracking categories per line ([API](https://developer.xero.com/documentation/api/accounting/trackingcategories)) | Per tracking option (not verified) |
| QBO | Class per row, location; Plus and Advanced only ([class](https://quickbooks.intuit.com/learn-support/en-us/help-article/class-list/track-transactions-class/L927QQfNV_US_en_US)) | Subdivided by class, customer or location ([budgets](https://quickbooks.intuit.com/learn-support/en-us/help-articles/how-to-create-edit-and-manage-budgets/00/239788)) |
| FreeAgent | 5 tracking groups of 25 labels ([tracking](https://support.freeagent.com/hc/en-gb/articles/38855408402706)) | none |
| e-Boekhouden | Kostenplaats per boeking, nested ([kostenplaatsen](https://www.e-boekhouden.nl/functies/kostenplaatsen)) | Budgetteren |
| SnelStart | Per account: Kostenplaats Nee / Niet verplicht / Verplicht ([kostenplaats](https://kennispleinweb.snelstart.nl/nl/kostenplaats-toevoegen-in-snelstart-web)) | |
| Conscribo | No kostenplaats; sub-accounts per activity | Begroting per period and account ([begroting](https://www.conscribo.nl/handleiding/Conscribo_boekhouding/Inrichting_en_beheer/een_begroting_invoeren.html/)) |
| Odoo | Analytic plans, Optional / Mandatory / Unavailable ([analytic](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/analytic_accounting.html)) | Budgeted / Achieved / Committed ([budget](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/budget.html)) |
| ERPNext | Cost Center tree, "Mandatory for Profit and Loss Account" ([dimensions](https://docs.frappe.io/erpnext/accounting-dimensions)) | Per cost centre and account; Stop / Warn / Ignore on overrun ([budgeting](https://docs.frappe.io/erpnext/user/manual/en/budgeting)) |

The cost centre is a per-line field, mandatory only on result accounts where it is enforced at all. Budget against actual is a report column. ERPNext's Warn option is the "people decide, OpenCash reminds" model. `docs/research/activiteiten.md` covers the second layer.

## 7. Language

- **Moneybird:** "In Moneybird gebruiken we de term 'Categorieën' in plaats van grootboekrekeningen" ([categorie](https://www.moneybird.nl/helpcenter/nl/articles/207276-categorie-toevoegen)). To help users choose it asks whether the amount changes the profit or loss, and uses bezit, schulden and eigen vermogen ([welke categorie](https://www.moneybird.nl/helpcenter/nl/articles/940982-welke-categorie-kies-je-voor-een-boeking)).
- **Conscribo:** inkomsten/uitgaven and bij/af on forms. Its page "(Grootboek)rekeningen" defines "Een grootboekrekening is een rubriek…" and advises "een stuk of vijftien rekeningen" ([rekeningen](https://www.conscribo.nl/aan-de-slag/grootboekrekeningen/)): it explains the word, it does not avoid it.
- **e-Boekhouden:** classic terms (mutatie, grootboekrekening, tegenrekening, memoriaal) with plain entry types "Geld ontvangen / Geld uitgegeven".
- **SnelStart:** a grootboekrekening is "een soort mapje" ([gebruik](https://kennisplein.snelstart.nl/snelstartpolaris/het-gebruik-van-grootboekrekeningen)).
- **FreeAgent:** "explain" a transaction; "accounting categories" ("your accountant might also call these nominal accounts"); a glossary ([glossary](https://support.freeagent.com/hc/en-gb/articles/15711433985810)).
- **Intuit Content Design:** describe the term simply first, then name it: "Here's a list of your tax categories. Accountants call this a chart of accounts." ([money terms](https://contentdesign.intuit.com/talking-to-customers/money-terms/)).
- **Nielsen Norman Group:** experts also want short text; put explanations for secondary readers in a separate layer ([plain language](https://www.nngroup.com/articles/plain-language-experts/)).

## 8. Balans and staat van baten en lasten

**How Dutch products group accounts.** Every product splits the chart into balans and resultaat, then groups by kind along the balans layout (vaste and vlottende activa, eigen vermogen, voorzieningen, schulden) and the result layout. Moneybird gives every category an RGS code ([grootboekschema](https://www.moneybird.nl/helpcenter/nl/articles/207279-grootboekschema-wijzigen)). SnelStart gives each account a type and a "functie" code that drives btw and reports ([grootboekrekeningen](https://kennispleinweb.snelstart.nl/nl/grootboekrekeningen-beheren-in-snelstart-web)). Conscribo numbers by rubriek (0 vaste activa and passiva, 1 liquide middelen, 4 kosten, 8 inkomsten) and explains activa as bezittingen and passiva as eigen vermogen plus schulden ([balans](https://www.conscribo.nl/aan-de-slag/de-balans-activa-en-passiva/)). Conscribo enters a starting balance per account as "Startsaldo", side "(Activa = links/bezittingen, Passiva = rechts/schulden)" ([balans inrichten](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-inrichting_en_beheer/het_inrichten_van_de_balans.html/)).

**The words in the law and in the verenigingen's own documents.**

- **The law:** BW 2:10 lid 2 obliges the bestuur to make "de balans en de staat van baten en lasten"; BW 2:48 lid 1: the bestuur "legt de balans en de staat van baten en lasten met een toelichting ter goedkeuring aan de vergadering over" (vendored `docs/specs/wetten-overheid/BWBR0003045_2026-07-01_0.xml`).
- **KVK:** "In het financieel overzicht moeten de bezittingen, schulden, inkomsten en uitgaven staan" ([KVK](https://www.kvk.nl/wetten-en-regels/bestuurder-van-een-vereniging-dit-zijn-de-regels-en-taken/)). **Ondernemersplein:** "Hierin zet u alle inkomsten en uitgaven van de vereniging" ([ondernemersplein](https://ondernemersplein.overheid.nl/bedrijfsvoering/rechtsvormen-en-organisatie/de-vereniging/)).
- **ABN AMRO** (search snippet only): the staat van baten en lasten is often called "resultatenrekening" or "exploitatierekening", and an overzicht van ontvangsten en uitgaven does not meet the legal requirement ([ABN AMRO](https://www.abnamro.nl/nl/zakelijk/speciaal-voor/verenigingen-en-stichtingen/jaarrekening.html)).
- **A student association:** the Overleg Studieverenigingen of the University of Twente shows a "Balans" in two columns "Activa | Passiva" and a "Resultatenrekening" explained against the "begroting" ([OS UT](https://os.utwente.nl/wp-content/uploads/2015/05/20150802-Financieel-jaarverslag-2014-2015.pdf)), with a separate kascommissie letter ([kascobrief](https://os.utwente.nl/wp-content/uploads/2015/05/20150805-OS-kascobrief-2014-2015.pdf)).
- OpenCash's own study of 11 jaarverslagen is in `docs/ARCHITECTURE.md` 4.8.

Verenigingen use three vocabularies side by side: the law's balans and staat van baten en lasten; their own balans (activa and passiva) and resultatenrekening or exploitatie with begroting against realisatie; and the government's bezittingen, schulden, inkomsten en uitgaven for laypeople. "Winst en verlies" fits no vereniging, and "Inkomsten en uitgaven" as a report title suggests a cash overview the law does not accept.

## 9. The kascommissie

ARCHITECTURE 4.5 gives the kascommissie a read-only role over the whole administration (BW 2:48 lid 2). What it checks, per two published guides:

- "De totalen per grootboekrekening globaal natellen en de eindsaldi doorchecken naar de saldibalans"; "Mutaties volgens grootboekrekeningen in de loop van het jaar beoordelen en zo nodig controleren met bescheiden"; "De openingsbalans controleren aan de hand van de gepubliceerde balans vorig boekjaar"; and a kas count with more than one person ([Handreiking kascontroles 2021, Steunpunt Kerkenwerk](https://www.refoweb.nl/data/upload/documents/Handreiking-kascontroles-2021.pdf)).
- Reserves on 1 January agree with last year's overview; bank balances agree with the bank's year statement; liquide middelen as "Totaal van kasgeld en geld op de bank"; "Controleer of de ontvangen contributie overeenkomt met het aantal leden"; "Vraag desgewenst inzage in onderliggende facturen/declaraties"; approval by authorised people; vorderingen received and schulden paid in the new year; costs of the old year paid in January included; budget against actual and against last year ([EHBO Nationale Bond, handreiking kascontrolecommissie](https://ehbonationalebond.nl/wp-content/uploads/2021/03/handreiking-kascontrolecommissie.pdf)).

So the kascommissie needs a grootboek per account with opening and closing balance, a saldibalans, the document behind each mutation one click away, who posted it and why, and last year's figures beside this year's. A booking the kascommissie reads needs its own URL so it can be linked and opened in tabs; a side sheet has none and leaves no room for the document beside the booking. NN/g: "Avoid modal dialogs for complex decision making that requires additional sources of information unavailable in the modal" ([NN/g](https://www.nngroup.com/articles/modal-nonmodal-dialog/)).

## 10. Further needs the products show

- **Transfers between own accounts.** Kasgeld to the bank or bank to savings is neither money in nor money out; without its own form it falls to the memoriaal.
- **Opening balances.** Conscribo's per-account Startsaldo, SnelStart's "Beginbalans en Memoriaal" and Moneybird's naming of the beginbalans as a memoriaal case all show it is its own task: a list of accounts with an amount each.
- **Year-end and accruals.** The EHBO checklist asks for vorderingen and schulden at year-end; contributie owed but unpaid is the common case, and Moneybird puts "Te ontvangen" on its home page.
- **Undo before posting.** Where posting is irreversible, every typo becomes a visible reversal pair. Xero, ERPNext, Odoo and Exact have a draft state.
- **Accessibility and keyboard.** A balance indicator in red and green alone fails WCAG 2.2 SC 1.4.1 ([Use of Color](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html)), and a changing total is a status message to announce without moving focus (SC 4.1.3, [Status Messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)). QBO publishes keyboard shortcuts, Alt+S to save a form ([shortcuts](https://quickbooks.intuit.com/learn-support/en-uk/help-article/product-setup/keyboard-shortcuts-quickbooks-online/L49aUqVh2_GB_en_GB)).
- **Phone capture.** Moneybird's app and FreeAgent's mobile app photograph receipts into bookings.
- **Search under encryption.** OpenCash encrypts descriptions and counterparty names with blind indexes only on exact fields (ARCHITECTURE 4.1), so free-text filters cannot run as SQL; 4.1 records the answer.

## 11. Where the findings landed

Recorded in `docs/ARCHITECTURE.md`:

- **4.12:** the forms Geld uit, Geld in, Overboeking and Memoriaal over one balanced booking; concepts visible only to their author, with no approval step; Corrigeren as one transaction posting the reversal and the corrected booking with a required reason, linked both ways; Kopiëren and recurring bookings; the beginbalans as one opening booking entered per account; the kasopname; the year-end checklist; matching a bank line to a Geld uit or Geld in booking; the Grootboek and the saldibalans among the reports.
- **4.10:** the document archive, "Nog te koppelen" and the PDF beside the booking.
- **4.1:** search decrypts one boekjaar on the server and filters it.

Not found in ARCHITECTURE on 2026-12-20, so still open: whether a memoriaal on a bank or kas account warns once bank lines exist for it, and whether the booking opens as a full page or a side sheet.
