<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Review of "Booking and ledger screens: what the industry does, and what OpenCash should do"

Review date 2026-12-16. Reviewed file: `bookkeeping-ux.md` in this folder. Every page below was fetched on the review date with a neutral user agent (`opencash-check`); Zendesk pages that refuse bots (Wave, FreeAgent) were read through the public Zendesk JSON API (`/api/v2/help_center/articles/<id>.json`). Quotes are as the fetch reported them.

## Verdict

The report's core finding holds: in every product checked, the manual journal is a secondary path and the vendor says so. Three load-bearing claims are weaker than the report states:

1. **"No product has a Grootboek item."** Most products list a general ledger report by name in their reports menu (e-Boekhouden, Conscribo, FreeAgent, Wave, Akaunting, Odoo, ERPNext). Only Moneybird lacks one, and Moneybird's own help admits its drill-down cannot move between categories and points to an export. Dutch kascommissie guides check the books per grootboekrekening. Hiding the ledger is the wrong call for OpenCash.
2. **Corrections.** The report's "Corrigeren" design (post the reversal, then open a new form) is not ERPNext's model as the cited page describes it, and it leaves a half-done correction when the user abandons the second step.
3. **Side Sheet for an entry.** It conflicts with the stable-URL, document-beside-booking and kascommissie use the report itself asks for.

The report also misses the kascommissie as a user, the document archive already decided in ARCHITECTURE 4.10, the kas, opening balances, the year-end and handover, and the encryption limits on search.

## 1. Evidence check (24 claims, 13 products and sources)

| # | Claim in the report | Source | Result |
|---|---|---|---|
| 1 | Moneybird: memoriaal "meestal niet nodig", via Inkomend > Toevoegen > "Of doorgaan zonder document" > Memoriaal | [Moneybird memoriaal](https://www.moneybird.nl/helpcenter/nl/articles/207163-een-memoriaalboeking-maken) | **Supported.** "Dat is meestal niet nodig, want Moneybird doet dit op de meeste plekken automatisch voor je"; the path matches; lines use "een debet of credit bedrag". |
| 2 | Conscribo: manual booking is "zeker niet hoe we aanbevelen" | [Conscribo routine](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/de_administratie_bijhouden.html/) | **Supported, but the report reads it too narrowly.** The sentence is about typing bank transactions in by hand instead of importing them, "(tenzij het echt niet anders kan)". That is exactly what OpenCash's core "Geld in / Geld uit" on a bank account is. See section 3.2. |
| 3 | Conscribo: inkomsten/uitgaven and bij/af by default, debet/credit an opt-in "Memoriaal weergave" | [Conscribo boekingsscherm](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/conscribo_boekhouding-financieel_gebruik-in_de_administratie_boeken/het_universele_boekingsscherm.html/) | **Supported** (the option "zorgt ervoor dat alle kopjes met 'inkomsten/uitgaven' en 'bij/af' worden veranderd naar 'debet/credit'"). Not mentioned by the report: manual btw lines need the memoriaal view switched on. |
| 4 | Conscribo Journaal: one row per booking line, filter by account, magnifier opens the transaction | [Conscribo journaal](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/conscribo_boekhouding-financieel_gebruik-overzichten_en_rapportages/het_journaal.html/) | **Supported.** It is its own menu item, Boekhouden > Journaal, and shows a "kant" (debit/credit side) column by default. So Conscribo does show debit/credit in its ledger list, which weakens the "debit/credit hidden" pattern. |
| 5 | Conscribo accounts are "rubrieken"; about 15 accounts advised | [Conscribo rekeningen](https://www.conscribo.nl/aan-de-slag/grootboekrekeningen/) | **Partly.** "Een stuk of vijftien rekeningen" is there. The page is titled "(Grootboek)rekeningen" and defines "Een grootboekrekening is een rubriek…", so Conscribo explains the word grootboekrekening; it does not avoid it. |
| 6 | Conscribo: memoriaal at Financieel > Boekingen > Memoriaal; "Vermeld altijd kort waaróm" | [Conscribo memoriaal](https://www.conscribo.nl/aan-de-slag/memoriaal-boeking/) | **Supported.** It adds that the kascommissie will thank you for the reason the next year. |
| 7 | Conscribo: editable while the period is open, closed after ALV approval, undoing a close needs a backup restore | [Conscribo boekingsperiodes](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/werken_met_boekingsperiodes.html/) | **Not supported.** The page only covers creating, editing and deleting periods; it says nothing about ALV approval, editing bookings or restoring a backup. The navigation table cites the memoriaal page for "closed after ALV approval", which does not say it either. |
| 8 | Conscribo beginbalans entered with a side, Activa or Passiva | [Conscribo balans inrichten](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-inrichting_en_beheer/het_inrichten_van_de_balans.html/) | **Supported.** Per account, field "Startsaldo", with "(Activa = links/bezittingen, Passiva = rechts/schulden)". Note: this is a per-account field, not a memoriaal. |
| 9 | Moneybird has no grootboekkaart item; ledger cards only as an export | [Moneybird export](https://www.moneybird.nl/helpcenter/nl/articles/207257-boekhouding-exporteren-grootboekkaarten-rgs-brugstaat-en-meer) | **Supported.** Instellingen > Boekhouding > Boekhouding exporteren, per boekjaar only. |
| 10 | Moneybird: click a category in a report to see its "specificatie" | [Moneybird doorklikken](https://www.moneybird.nl/helpcenter/nl/articles/223935-doorklikken-van-ene-naar-andere-categorie) | **Supported, with a caveat the report leaves out:** the page says moving from one category to the next is not directly possible (open each in a new tab) and points to the export for a full overview. The model the report recommends is the one the vendor itself works around. |
| 11 | Moneybird reports | [Moneybird rapporten](https://www.moneybird.nl/helpcenter/nl/articles/207260-rapporten) | **Supported.** Includes a "kolommenbalans", which the OpenCash recommendation does not carry over. |
| 12 | Moneybird: editable until a period is locked | [Moneybird vergrendelen](https://www.moneybird.nl/helpcenter/nl/articles/207253-periodes-vergrendelen) | **Supported.** Locked items cannot be edited or deleted; you unlock by moving the date back, after "overleg eerst met je adviseur of accountant". |
| 13 | Moneybird home: Saldo, Te ontvangen, Te betalen, count of unprocessed transactions | [Moneybird overzicht](https://www.moneybird.nl/helpcenter/nl/articles/752966-de-overzichtspagina-in-moneybird) | **Supported.** |
| 14 | SnelStart Web has "Grootboeken" at the top level | [SnelStart functionaliteiten](https://kennispleinweb.snelstart.nl/nl/functionaliteiten-in-snelstart-web) | **Not supported by this page.** It lists Verkopen, Inkopen, Artikelen, Kas en Bank, Financieel, Administratiebeheer, Overig; "Grootboekrekeningen" appears only as an extra function. (The report's table and its "no product has Grootboek" claim also contradict each other here.) |
| 15 | e-Boekhouden: memoriaal off until switched on; Overzichten > Grootboek with cumulatie; advice to undo a mutation instead of deleting | [e-Boekhouden manual](https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf) | **Supported** (sections 1.3, 2.3, 2.4). Missed by the report: 1.2.2 "Geld ontvangen / Geld uitgegeven" is a manual entry on any "betaalmiddel" with no bank import, and 5.3.3 "Invoeren als mutatie" opens a split screen with the uploaded document on the right. Both matter for the core (sections 3.2 and 3.4). |
| 16 | QBO: avoid journals unless needed; ask your accountant | [QBO journal entry](https://quickbooks.intuit.com/learn-support/en-uk/help-article/accounting-bookkeeping/create-journal-entry-quickbooks-online/L6Bzy9mT9_GB_en_GB) | **Partly.** The page says "If you're not certain, consult your accountant to avoid errors". It does not say to avoid journals. Prefilling the balancing amount: the page says QBO "may" do it, not reliably. |
| 17 | QBO reverse: same number plus "R", dated the first of next month | [QBO reverse](https://quickbooks.intuit.com/learn-support/en-uk/help-article/journal-entries/reverse-delete-journal-entry-quickbooks-online/L2prlrnkh_GB_en_GB) | **Supported.** No other link is described. |
| 18 | FreeAgent: lists ways to avoid a journal; journals need full access; no journals on a bank category | [FreeAgent JE](https://support.freeagent.com/hc/en-gb/articles/115001222304) | **Supported.** Also: "Difference" red, green at zero; attachments by upload or saved files (mobile app). |
| 19 | FreeAgent reverse: today's date by default, no link | [FreeAgent reverse](https://support.freeagent.com/hc/en-gb/articles/4418950214930) | **Supported.** Missed by the report: "the attachment won't be added to the newly copied or reversed journals". |
| 20 | FreeAgent general ledger reached by clicking a figure | [FreeAgent Show Transactions](https://support.freeagent.com/hc/en-gb/articles/115001217090) | **Partly.** Drill-down exists, but the report is also a named menu item: Accounting > Reports > "Show Transactions" in the "Detailed" section ("also sometimes called the nominal ledger or general ledger"). |
| 21 | Wave JE only for activity "that doesn't involve money changing hands"; Save greyed out until balanced | [Wave JE](https://support.waveapps.com/hc/en-us/articles/360039436812) | **Supported.** |
| 22 | Sage reverse keeps the original date, no link | [Sage reverse](https://gb-kb.sage.com/portal/app/portlets/results/viewsolution.jsp?solutionid=222001000100001) | **Supported.** Sage suggests the user edit the reference by hand to show it is a reversal. |
| 23 | ERPNext: Cancel + Amend with "Amended From"; reversed pairs hidden by default via "Show Cancelled Entries" | [ERPNext correct](https://docs.frappe.io/erpnext/correct-a-submitted-accounting-entry) | **Partly.** Cancel, Amend (copy with suffix "-1") and Reverse Journal Entry (once, amounts not editable) are there. "Amended From" is not on this page. The page says that with the option off cancelled documents do not appear, not that off is the default. ERPNext's "Cancel" also differs from OpenCash's reversal: the cited page describes cancellation as removing a document from the GL view, which OpenCash must never do for a posted entry. |
| 24 | Akaunting general ledger opened from Categories, Balance Sheet or Trial Balance | [Akaunting GL](https://akaunting.com/hc/docs/double-entry-accounting/general-ledger/) | **Partly.** It is also a menu item: Reports > Accounting > General Ledger. |
| 25 | Odoo: SHA-256 hash chain; cancelled not deleted with the audit trail on | [Odoo inalterability](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/data_inalterability.html) | **Partly.** The hash chain and a "Data Inalterability Check Report" for auditors are there. Cancellation versus deletion is not on this page. |
| 26 | Xero manual journals cover "what bank feeds and invoices miss" | [Xero glossary](https://www.xero.com/my/glossary/journal-entry/) | **Supported.** The same page lists cash payments as a use, which is OpenCash's kas case. |
| 27 | Sportvisserij IB 43 and IB 44 (jaarrekening, kascommissie) | [IB 44](https://sportvisserijnederland.nl/files/ib_44_2024_kascommissie-pdf_8574.pdf) | **Dead link.** It returns 301 to the home page of sportvisunie.nl. Replace with the guides used in section 2. |

**Summary of the evidence:** the memoriaal-is-secondary claim stands (rows 1, 2, 15, 18, 21, 26). The "no Grootboek item" claim fails (rows 4, 14, 15, 20, 24). The "debit/credit hidden" claim holds for forms only, not for ledger lists (rows 3, 4). The "corrections link weakly" claim holds (rows 17, 19, 22), but the ERPNext model it recommends is described more strongly than the source shows (row 23). Conscribo's wording claim holds with the caveat in row 5. Two citations do not support their claims (rows 7, 14) and one is dead (row 27).

## 2. What the report missed

### 2.1 The kascommissie is a user, and it works per grootboekrekening

The report designs for the penningmeester only. ARCHITECTURE already gives the kascommissie a read-only role over the whole administration (BW 2:48 lid 2), and v0.2.0 ships it. What a kascommissie checks, per two published guides:

- "De totalen per grootboekrekening globaal natellen en de eindsaldi doorchecken naar de saldibalans"; "Mutaties volgens grootboekrekeningen in de loop van het jaar beoordelen en zo nodig controleren met bescheiden"; "De openingsbalans controleren aan de hand van de gepubliceerde balans vorig boekjaar" ([Handreiking kascontroles 2021, Steunpunt Kerkenwerk](https://www.refoweb.nl/data/upload/documents/Handreiking-kascontroles-2021.pdf)).
- Reserves on 1 January agree with last year's overview; bank balances agree with the bank's year statement; "Controleer of de ontvangen contributie overeenkomt met het aantal leden"; "Vraag desgewenst inzage in onderliggende facturen/declaraties"; approval by authorised people; budget versus actual and versus last year ([EHBO Nationale Bond, handreiking kascontrolecommissie](https://ehbonationalebond.nl/wp-content/uploads/2021/03/handreiking-kascontrolecommissie.pdf)).

So the kascommissie needs: a grootboek per account with opening and closing balance, a saldibalans (trial balance), the document behind each mutation one click away, who posted and approved it, and last year's figures beside this year's. None of this is in the recommended navigation.

### 2.2 The document archive and "Nog te koppelen" are already decided

ARCHITECTURE 4.10 (owner, 2026-12-14) says every bon, factuur, declaratie and bank statement goes into one archive per vereniging, searchable by date, amount, counterparty, commissie, boekjaar and status, with a "Nog te koppelen" inbox and PDFs viewable "naast de boeking". The report puts "2 documenten zonder boeking" on the home page but gives the archive no place in the navigation and does not let a document start a booking. e-Boekhouden's "Invoeren als mutatie" does exactly that: right-click an uploaded file, a split screen opens with the entry form on the left and the document on the right ([manual 5.3.3](https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf)). Moneybird adds receipts by phone app, by e-mail address, or by upload ([Moneybird purchase invoices](https://www.moneybird.com/features/purchase-invoices/)); Conscribo creates a booking from a forwarded invoice in a crediteureninbox ([Conscribo inbox](https://www.conscribo.nl/aan-de-slag/crediteureninbox-en-declaraties-boeken/)).

### 2.3 The kas

Cash never arrives by camt.053, so for the kas the manual "Geld in / Geld uit" form is the permanent main path, not a stopgap. e-Boekhouden's "Geld ontvangen / Geld uitgegeven" takes any "betaalmiddel" for that reason ([manual 1.2.2](https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf)). Two things the report misses: a transfer between own accounts (kasgeld storten op de bank, bank to spaarrekening), which otherwise forces a student into the memoriaal; and the kas count. ARCHITECTURE's year-end checklist already names "kasopname"; the guides check "liquide middelen" as "Totaal van kasgeld en geld op de bank" ([EHBO](https://ehbonationalebond.nl/wp-content/uploads/2021/03/handreiking-kascontrolecommissie.pdf)) and ask for a counting procedure with more than one person ([Steunpunt Kerkenwerk](https://www.refoweb.nl/data/upload/documents/Handreiking-kascontroles-2021.pdf)).

### 2.4 Opening balances

The report sends opening balances to the memoriaal. Conscribo uses a per-account "Startsaldo" with the side chosen as Activa or Passiva ([Conscribo](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-inrichting_en_beheer/het_inrichten_van_de_balans.html/)); SnelStart groups "Beginbalans en Memoriaal" under Financieel ([SnelStart memoriaal](https://kennispleinweb.snelstart.nl/nl/memoriaalboeking-in-snelstart-web)); Moneybird names the beginbalans as the case where a memoriaal is needed ([Moneybird](https://www.moneybird.nl/helpcenter/nl/articles/207163-een-memoriaalboeking-maken)). ARCHITECTURE decides a beginbalans import (and XAF later) that the kascommissie checks. A first-year student should fill in a list of accounts with an amount each, not write a 30-line balanced journal.

### 2.5 The year-end and the handover

ARCHITECTURE has a year-end checklist (kasopname, open debiteuren, overlopende posten), the wisselchecklist, the handover report and printable jaarstukken within six months (BW 2:48 lid 1). The report files "Boekjaren" under Instellingen and gives the year-end no place. SnelStart puts "Jaarafsluiting" under Financieel next to the memoriaal ([SnelStart features](https://kennispleinweb.snelstart.nl/nl/functionaliteiten-in-snelstart-web)). For a vereniging the yearly close and the board change are the two moments the software matters most.

### 2.6 Accruals and member receivables

The "Geld in / Geld uit" form books on payment. A vereniging's jaarrekening still needs vorderingen and schulden at year-end: the EHBO checklist asks whether vorderingen were received and schulden paid in the new year, and whether costs of the old year paid in January are included ([EHBO](https://ehbonationalebond.nl/wp-content/uploads/2021/03/handreiking-kascontrolecommissie.pdf)). In the report's design those all fall to the memoriaal, the form the student does not understand. Contributie owed but unpaid is the common case; Moneybird puts "Te ontvangen" on its home page ([Moneybird](https://www.moneybird.nl/helpcenter/nl/articles/752966-de-overzichtspagina-in-moneybird)).

### 2.7 Search under per-tenant encryption

ARCHITECTURE 4.1 encrypts omschrijvingen, memoteksten and counterparty names, with blind indexes only for exact IBAN, invoice number, member number and e-mail. Free-text search and "filter by omschrijving" in the Boekingen list and the archive therefore cannot run as SQL. The report proposes filterable lists without noting this. A vereniging has a few thousand lines a year, so decrypting one boekjaar server-side and filtering in memory is likely fine, but it is a design point to settle before the list is built.

### 2.8 Audit information on the entry

AWR art. 52 lid 6 drives ARCHITECTURE's rule that an automatic booking records "OpenCash automatisch", the rule and who enabled it; every entry records who posted it. The report's entry view shows no "geboekt door / op / reden". A kascommissie needs it ([EHBO](https://ehbonationalebond.nl/wp-content/uploads/2021/03/handreiking-kascontrolecommissie.pdf): approval by authorised people).

### 2.9 Accessibility, keyboard and phone

- The "Verschil red until zero, green at zero" indicator relies on colour alone, which fails WCAG 2.2 SC 1.4.1 ([Use of Color](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html)); and the changing total is a status message that must be announced without moving focus (SC 4.1.3, [Status Messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)).
- Products for bookkeepers support keyboard entry (QBO publishes shortcuts, Alt+S to save a form, [QBO shortcuts](https://quickbooks.intuit.com/learn-support/en-uk/help-article/product-setup/keyboard-shortcuts-quickbooks-online/L49aUqVh2_GB_en_GB)). The memoriaal grid needs a defined Tab and Enter flow and an account combobox that accepts a typed number.
- Receipts are photographed on a phone (Moneybird app, [Moneybird](https://www.moneybird.com/features/purchase-invoices/); FreeAgent's mobile app feeds saved files into journals, [FreeAgent JE](https://support.freeagent.com/hc/en-gb/articles/115001222304)). The declaratieportaal (v0.2.0) already takes a photo; the penningmeester's own "Geld uit" form should too.

### 2.10 Undo before posting

Posting is irreversible in OpenCash, and every typo becomes a visible reversal pair that the kascommissie must read. Xero, ERPNext, Odoo and Exact have a draft state (report's own table). The report frames a draft only as an approval question; it is also the cheapest guard against noise.

### 2.11 Recurring and copied bookings

FreeAgent offers recurring journals and "Copy to new journal entries" ([FreeAgent copy](https://support.freeagent.com/hc/en-gb/articles/4418950214930)). For a vereniging (zaalhuur, insurance, a yearly depreciation) "Kopiëren" is cheap and covers most of it; recurring can wait.

## 3. Where the recommendation conflicts or is weaker than an alternative

### 3.1 Hiding the Grootboek

**Conflict.** The kascommissie works per grootboekrekening and against a saldibalans (section 2.1). Most products list the ledger as a report (rows 4, 15, 20, 24; Wave "Account Transactions (General Ledger)" and Odoo/ERPNext "General Ledger" in the report's own section 3). Moneybird, the model for hiding it, ships a kolommenbalans and a grootboekkaart export and admits its drill-down is clumsy (rows 9 to 11).

**Instead:** under Rapporten add **Grootboek** (pick an account and a period; beginsaldo, lines, running saldo, eindsaldo; prev/next account) and **Saldibalans** (every account with opening balance, movements and closing balance, each figure a link). Keep the drill-down from Balans and Staat van baten en lasten as a second door. Use the word "Grootboek": the guides the kascommissie follows use it, and Conscribo explains it rather than avoiding it (row 5). A tooltip covers the student.

### 3.2 The split button "Geld uit / Geld in / Memoriaal"

**Fits the core, with two gaps.** e-Boekhouden proves the manual money-in/money-out form without bank import (row 15), so the forms are right for the core and permanent for the kas. Gaps:

- **No transfer between own accounts.** Add **Overboeking** (bank, kas, spaar, Mollie) so a deposit of kasgeld never needs the memoriaal.
- **Double counting when camt.053 arrives.** Conscribo advises against hand-typed bank lines exactly because the import is the record (row 2). Bank bookings made by hand in the core will meet imported lines once bank import ships (v0.2.0). Plan the match now: an imported line proposes the existing manual booking with the same amount and date, as ARCHITECTURE 4.10 already does for documents.
- **The split button itself.** A split button has a default action; it is not clear which of the three that is, and the menu hides the others. Three visible buttons, or one "Nieuw" menu with no default, is clearer and costs no text. Better still, let a dropped or photographed document open "Geld uit" with the document beside it (section 2.2).

### 3.3 The side Sheet for an entry

**Conflict.** ARCHITECTURE 4.10 wants the PDF viewed beside the booking; a Sheet already sits beside the ledger, so the document has no room. A Sheet has no URL of its own, so the kascommissie cannot link to or open several entries in tabs, and it blocks the list behind it. NN/g: "Avoid modal dialogs for complex decision making that requires additional sources of information unavailable in the modal" ([NN/g](https://www.nngroup.com/articles/modal-nonmodal-dialog/)).

**Instead:** a full page `/boekingen/{id}` with the entry and its audit line on the left and the document on the right, as e-Boekhouden's split screen does (row 15). Ledger rows link to it (Ctrl-click opens a tab). Drop the Sheet.

### 3.4 Corrections

**Weaker than an alternative.** "Post the tegenboeking, then open a prefilled form" leaves the original undone and nothing in its place when the student closes the tab. ERPNext's Amend opens a draft copy of a cancelled document (row 23), which is not the same as a posted reversal.

**Instead:** one **Corrigeren** form, prefilled with the original, that on submit posts the reversal and the corrected entry in one database transaction, with a required reason, and both linked ("Corrigeert #87", "Gecorrigeerd door #142"). Offer **Tegenboeken** alone for an entry that should not exist. Settle the date rule: the original date while its boekjaar is open, else the first day of the open boekjaar (QBO uses the first of next month, Sage the original date, FreeAgent today: rows 17, 19, 22). Carry the document link to the correction; FreeAgent drops attachments on reversal (row 19), which is the failure to avoid. In the Grootboek show reversed pairs muted, not hidden, by default; a kascommissie should not have to know a toggle exists, and exports never hide them.

### 3.5 Instellingen holding Boekjaren

The boekjaar is work, not setup: opening balances, the year-end checklist, jaarstukken, the bestuurswissel. Put a **Jaarafsluiting** (or "Boekjaar") work item in the sidebar, as SnelStart does under Financieel (row 14), and keep only the boekjaar's settings in Instellingen.

### 3.6 Debit and credit in the ledger

The report hides debit/credit on forms (good, Conscribo row 3) but its own ledger view shows Debet and Credit columns. That is right for a report the kascommissie reads (Conscribo's Journaal shows "kant", row 4), so make the split explicit: plain words on forms, debet/credit on reports with a tooltip.

## 4. Ranked changes to the recommendation

1. **Add Grootboek and Saldibalans under Rapporten; keep the word "Grootboek".** The kascommissie checks totals per grootboekrekening against a saldibalans ([Steunpunt Kerkenwerk](https://www.refoweb.nl/data/upload/documents/Handreiking-kascontroles-2021.pdf)); most products list a ledger report ([FreeAgent](https://support.freeagent.com/hc/en-gb/articles/115001217090), [Akaunting](https://akaunting.com/hc/docs/double-entry-accounting/general-ledger/), [Conscribo](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/conscribo_boekhouding-financieel_gebruik-overzichten_en_rapportages/het_journaal.html/), [e-Boekhouden 2.3](https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf)).
2. **Replace the side Sheet with a booking page at `/boekingen/{id}`, document on the right, audit line (geboekt door, op, reden, gecorrigeerd door) on top.** ARCHITECTURE 4.10; [NN/g](https://www.nngroup.com/articles/modal-nonmodal-dialog/); [e-Boekhouden 5.3.3](https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf); [EHBO approvals](https://ehbonationalebond.nl/wp-content/uploads/2021/03/handreiking-kascontrolecommissie.pdf).
3. **Make Corrigeren one atomic submit (reversal plus corrected entry), reason required, date rule for a closed boekjaar, document link carried over, reversed pairs muted not hidden.** [ERPNext](https://docs.frappe.io/erpnext/correct-a-submitted-accounting-entry), [FreeAgent](https://support.freeagent.com/hc/en-gb/articles/4418950214930), [QBO](https://quickbooks.intuit.com/learn-support/en-uk/help-article/journal-entries/reverse-delete-journal-entry-quickbooks-online/L2prlrnkh_GB_en_GB), [Sage](https://gb-kb.sage.com/portal/app/portlets/results/viewsolution.jsp?solutionid=222001000100001), [Conscribo reason](https://www.conscribo.nl/aan-de-slag/memoriaal-boeking/).
4. **Add a Documenten item with "Nog te koppelen", and let a document start a booking.** ARCHITECTURE 4.10; [e-Boekhouden 5.3.3](https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf); [Moneybird](https://www.moneybird.com/features/purchase-invoices/); [Conscribo inbox](https://www.conscribo.nl/aan-de-slag/crediteureninbox-en-declaraties-boeken/).
5. **Add Overboeking beside Geld in and Geld uit; drop the split button for visible choices; plan the manual-to-imported match for v0.2.0.** [e-Boekhouden 1.2.2](https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf); [Conscribo routine](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/de_administratie_bijhouden.html/).
6. **A dedicated Beginbalans screen (one amount per account, side from the account's kind), not a memoriaal.** [Conscribo Startsaldo](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-inrichting_en_beheer/het_inrichten_van_de_balans.html/); [Steunpunt Kerkenwerk, openingsbalans](https://www.refoweb.nl/data/upload/documents/Handreiking-kascontroles-2021.pdf).
7. **A Jaarafsluiting work item: checklist (kasopname, nog te ontvangen and nog te betalen as guided steps that write the memoriaal), jaarstukken, handover report.** ARCHITECTURE year-end and wissel sections; [SnelStart](https://kennispleinweb.snelstart.nl/nl/functionaliteiten-in-snelstart-web); [EHBO items 5 to 9](https://ehbonationalebond.nl/wp-content/uploads/2021/03/handreiking-kascontrolecommissie.pdf).
8. **Define the kascommissie's view:** the same sidebar without Nieuw and Instellingen, last year's figures beside this year's in every report. [EHBO](https://ehbonationalebond.nl/wp-content/uploads/2021/03/handreiking-kascontrolecommissie.pdf).
9. **Accessibility of the memoriaal form:** Verschil shown as text and icon, not colour alone, announced as a status message; a documented Tab and Enter flow; Ctrl+S or Alt+S to post. [WCAG 1.4.1](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html), [WCAG 4.1.3](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html), [QBO shortcuts](https://quickbooks.intuit.com/learn-support/en-uk/help-article/product-setup/keyboard-shortcuts-quickbooks-online/L49aUqVh2_GB_en_GB).
10. **Reframe owner question 2:** a "concept" (unposted, outside the ledger) for the penningmeester's own use, separate from any approval step. Drafts in Xero, ERPNext, Odoo and Exact per the report's own table; posting is irreversible ([Moneybird lock](https://www.moneybird.nl/helpcenter/nl/articles/207253-periodes-vergrendelen) shows what editable systems rely on instead).
11. **Settle search under encryption before building the lists:** decrypt one boekjaar server-side and filter in memory, or limit search to the blind-indexed fields. ARCHITECTURE 4.1.
12. **Home: add "Te ontvangen" (open contributie and other vorderingen).** [Moneybird](https://www.moneybird.nl/helpcenter/nl/articles/752966-de-overzichtspagina-in-moneybird); [EHBO contributie check](https://ehbonationalebond.nl/wp-content/uploads/2021/03/handreiking-kascontrolecommissie.pdf).
13. **Camera capture on the Geld uit form on a phone.** [Moneybird](https://www.moneybird.com/features/purchase-invoices/); [FreeAgent](https://support.freeagent.com/hc/en-gb/articles/115001222304).
14. **"Kopiëren" on a booking; recurring bookings after v0.2.0.** [FreeAgent](https://support.freeagent.com/hc/en-gb/articles/4418950214930).
15. **Fix the report's citations:** rows 7 and 14 do not support their claims, row 27 is dead, rows 16, 20, 23, 24 and 25 overstate.
