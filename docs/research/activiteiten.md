<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

**Final term (owner, 2026-12-16): subkostenplaats** (Dutch UI "Subkostenplaats", English "Sub cost centre"), with a two-digit number under its kostenplaats ("210.01 Borrel november") and an "Actief" switch; `docs/ARCHITECTURE.md` 4.5 records the decision. This record keeps its original wording.

# Activities (activiteiten) under commissies: research and recommendation

Research for OpenCash, 2026-12-16. Context: ARCHITECTURE 4.5 ("Binnen een commissie kan de vereniging een laag activiteiten aanzetten") and `.claude/memory/kostenplaatsen.md`. Owner decision of 2026-12-16, given during this research: an activity is a name under a commissie that a booking line can carry, with no budget, dates or status. Sections 1 and 2 are kept short and only support that shape; section 3 is the recommendation.

This is a dated research record, not the decision. Later owner decisions of 2026-12-16 removed the commissie roles, made a commissie a plain kostenplaats under which any activity can hang, and took the kostenplaats and activity off the declaratie form. Where section 3 assumes a commissie-penningmeester, commissieleden or a submitter who picks a commissie or activity, `docs/ARCHITECTURE.md` 4.5 decides.

## 1. How bookkeeping packages model a second dimension

Official vendor sources only. "Not found" means not verified, not absent. Several help centres (Xero Central, Exact Online support) render with JavaScript and could not be read, so some points rest on the vendor's API specification.

| Package | Activity under a cost centre? | Budget / dates / status | Dependent select | Combination rule |
|---|---|---|---|---|
| Conscribo | No dimension at all; an activity is a sub-account ("subrekening") under an account such as "Activiteiten" ([manual](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-inrichting_en_beheer/conscribo_boekhouding-inrichting_en_beheer-het_rekeningschema/beginnen_met_conscribo__posten_aanmaken.html/)) | Begroting per rekening and boekjaar only ([begroting](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-inrichting_en_beheer/een_begroting_invoeren.html/)); the resultatenrekening sums subrekeningen with expand/collapse ([resultaatrekening](https://www.conscribo.nl/handleiding/conscribo_boekhouding/conscribo_boekhouding-financieel_gebruik/conscribo_boekhouding-financieel_gebruik-overzichten_en_rapportages/de_resultaatrekening.html/)) | n/a | n/a |
| e-Boekhouden | Yes, as a sub-kostenplaats in one tree ("Onbeperkt kostenplaatsen, ook op meerdere niveaus", "Houd commissies en evenementen gescheiden", [product page](https://www.e-boekhouden.nl/functies/kostenplaatsen); `KostenplaatsParentId` in the [SOAP API](https://soap.e-boekhouden.nl/soap.asmx?op=GetKostenplaatsen)) | Budget per kostenplaats, dates, status: not found; only unused kostenplaatsen can be deleted ([manual](https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf) §4.1); report rolls children up ("gesaldeerd saldo", §4.2) | One kostenplaats select per line | not found |
| Moneybird | No; flat projects ([help](https://www.moneybird.nl/helpcenter/nl/articles/207290-projecten-gebruiken-en-bewerken)) | Hours budget, `active`/`archived` ([API](https://developer.moneybird.com/api/projects/)) | n/a | Projects only on P&L categories |
| Exact Online | No; kostenplaats, kostendrager and project are independent line fields ([transaction lines](https://start.exactonline.nl/docs/HlpRestAPIResourcesDetails.aspx?name=FinancialTransactionTransactionLines)) | `EndDate`; budget per GL × kostenplaats × kostendrager ([budgets](https://start.exactonline.nl/docs/HlpRestAPIResourcesDetails.aspx?name=BudgetBudgets)) | not found | Per GL account `UseCostcenter`/`UseCostunit` optional/mandatory/no ([GL accounts](https://start.exactonline.nl/docs/HlpRestAPIResourcesDetails.aspx?name=FinancialGLAccounts)) |
| Twinfield | Dim 2 cost centre, dim 3 project ([dimensions](https://developers.twinfield.com/documentation/getting-started/dimensions)); a project "can be link[ed] to a cost centre" ([WK help](https://taasupportportal.wolterskluwer.com/uk/article/Projects-3125708)), enforcement not found | Projects `validfrom`/`validtill`, status active/hide/deleted; budget GL × dim2 × dim3 ([budget API](https://developers.twinfield.com/documentation/api/master-data/budget/)) | not found | GL `childvalidations` on levels 2 and 3 ([GL API](https://developers.twinfield.com/documentation/api/master-data/general-ledger-accounts/)) |
| SnelStart | One kostenplaats axis, no hierarchy found ([kennisplein](https://kennisplein.snelstart.nl/klanten/s/article/kostenplaatsen-in-versie-12)) | not found | n/a | Per GL: Nee / Niet verplicht / Verplicht ([GL setup](https://kennisplein.snelstart.nl/klanten/s/article/grootboekrekeningen-instellen-voor-kostenplaatsen)) |
| Xero | No; at most 2 independent tracking categories per line ([OpenAPI spec](https://github.com/XeroAPI/Xero-OpenAPI/blob/master/xero_accounting.yaml)) | ACTIVE/ARCHIVED; TRACKING budgets; P&L filter by one or two categories (same spec) | not found | not found |
| QuickBooks Online | Sub-classes up to five levels ([classes](https://quickbooks.intuit.com/learn-support/en-us/help-article/class-list/create-manage-classes-quickbooks-online/L1QzEOUxM_US_en_US)); location and project are separate axes ([projects](https://quickbooks.intuit.com/learn-support/en-us/help-article/manage-projects/set-create-projects-quickbooks-online/L9GAdLMyT_US_en_US)) | Class inactive; project dates and status; budget by class ([budgets](https://quickbooks.intuit.com/learn-support/en-us/help-article/class-list/set-budget-targets-class/L9IHc4ite_US_en_US)) | No | Only a dismissable "no class" warning |
| Odoo 18 | Sub-plans group accounts inside one axis; a second axis is a second root plan ([analytic accounting](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/analytic_accounting.html); [analytic_plan.py](https://github.com/odoo/odoo/blob/18.0/addons/analytic/models/analytic_plan.py)) | Account `active` only; dated budgets with states ([budget](https://www.odoo.com/documentation/18.0/applications/finance/accounting/reporting/budget.html)) | No; one distribution widget, a column per root plan | Applicability per plan: optional / mandatory / unavailable by GL prefix, document type, product category |

**The e-Boekhouden term and the Dutch UI word.** e-Boekhouden calls the nested level a **subkostenplaats** under a **hoofdkostenplaats**. Its manual (§4.1): "Heeft u een kostenplaats aangemaakt en wilt u deze verder verdiepen met sub-kostenplaatsen? Selecteer dan de gewenste kostenplaats en klik op Toevoegen", and "Alleen kostenplaatsen waarop géén mutaties zijn geboekt zijn te verwijderen" (<https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf>). Its SOAP documentation (GetKostenplaatsen) describes `KostenplaatsParentID` as "Indien subkostenplaats, onder welke hoofdkostenplaats valt deze?" (<https://cdn.e-boekhouden.nl/handleiding/Documentatie_soap.pdf>). It does nest under a kostenplaats. A booking line picks it through the one field "Kostenplaats" ("Bij elke boeking kies je naast de grootboekrekening ook een kostenplaats", <https://www.e-boekhouden.nl/functies/kostenplaatsen>), and a mutatieregel carries a single `KostenplaatsID` (SOAP documentation, GetMutaties). The parent and the child are one select over the tree, not two selects. The same product page uses the word "activiteit" in prose ("Je koppelt kosten en opbrengsten aan een project, afdeling of activiteit") and advises "Houd commissies en evenementen gescheiden". Exact's **kostendrager** is a different thing: a separate axis next to the kostenplaats, with no parent link between the two ([cost units API](https://start.exactonline.nl/docs/HlpRestAPIResourcesDetails.aspx?name=HRMCostunits); Exact's blog calls a project "een extra rapportagedimensie die je naast kostenplaatsen en -dragers kan gebruiken", <https://www.exact.com/nl/blog/dienstverlening/meer-grip-op-cijfers-met-analytische-dimensies>). "Kostendrager" therefore names an independent axis, the opposite of OpenCash's nested layer.

Recommended UI word: **"Activiteit"**. The associations' own regulations, forms and ALV reports use it (PAP, A-Eskwadraat, section 2), and the market terms either describe another model (kostendrager) or are jargon for the same tree (subkostenplaats) that a penningmeester of a student association does not use.

What recurs:

1. **Where an activity sits under a cost centre, it is a child node of the same axis** (e-Boekhouden sub-kostenplaats, QBO sub-class, Odoo sub-plan, Conscribo subrekening), and reports roll children up into the parent. A line carries one node of the tree. This is the hierarchy the student associations use (section 2).
2. **No package documents a second select filtered by the first.** The packages with two axes show independent selects (Exact, Twinfield, Xero, QBO, Odoo), and their combination rules run from GL account to dimension, never dimension to dimension. The owner's dependent select is the UI form of rule 1 with the parent shown as its own field.
3. **A used dimension value is archived or hidden, never deleted.** Dates and lifecycle status are rare (Twinfield projects, QBO projects); cost centres get at most an active flag or end date.
4. **The two Dutch packages verenigingen use most keep one axis**: Conscribo with sub-accounts, e-Boekhouden with a kostenplaats tree that it advertises for "commissies en evenementen".

## 2. What Dutch student associations do in practice

The earlier OpenCash research downloaded about 320 public documents (statutes, huishoudelijke reglementen, beleidsplannen, ALV minutes and financial reports) of the 57 associations. I searched that corpus again for activity terms (`per activiteit`, `afrekening`, `inleg`, `aanbetaling`, `vooruitbetaald`, `vooruit ontvangen`, `deelnemersbijdrage`). The earlier research does not record how the "10 of 57" in ARCHITECTURE 4.5 was counted, so I cannot re-check that number; the evidence below is what the documents show.

### 2.1 Results per activity in the reports to the ALV

- **Studievereniging PAP (Utrecht), Financieel Jaarverslag 2024-2025.** The staat van baten en lasten is a table per post with the columns "Debet (kosten)", "Credit (opbrengsten)", "Resultaat", "Begroting" and "Verschil met begroting". Under the heading "Commissies" each line is a commissie or an activity with its own account number: "4110: Introweekend -€5.510,97 €5.503,75 -€7,22 -€5,- -€2,22", "4140: Studiereis -€31.513,88 €29.730,- -€1.783,88 -€750,- -€1.033,88", "Ledenweekend". The toelichting then has one paragraph per activity with the participants' price, the number who paid, "ledenbijdrage", subsidies and the final result ("De prijs voor het introweekend was €53,50 per persoon. In totaal hebben 80 leden het volledige bedrag betaald. ... Het uiteindelijke resultaat is een verlies van €2,22."). <https://27090518.fs1.hubspotusercontent-eu1.net/hubfs/27090518/Financieel%20Jaarverslag%202024-2025%20(1).pdf>
  - PAP keeps its books in Conscribo ("verrekeningen in het boekhoudprogramma Conscribo", same document), and it gets the per-activity view by giving each large activity its own grootboekrekening (4110, 4120, 4140), with smaller commissies grouped (4300 "Ontspannende activiteiten" holds the Accie and Chefcie). That is the workaround a package without an activity dimension forces.
  - The text also shows the cost of the workaround: "De bedragen zoals te vinden in tabel 2 zijn hoger vanwege dubbele boekingen in het boekhoudprogramma."
- **PAP, Herbegrotingsvoorstel KALV 2024-2025:** the same layout mid-year, per activity, with "Ten tijde van schrijven is alleen een aanbetaling gedaan voor de accommodatie van het ledenweekend. Deze aanbetaling bedroeg €1.106,50." <https://27090518.fs1.hubspotusercontent-eu1.net/hubfs/27090518/Herbegrotingsvoorstel%20DEFINITIEF%20KALV%202024-2025.pdf>
- **PAP, Financieel Reglement**, the rules behind that report:
  - 4.2: the commissiepenningmeester "is verantwoordelijk voor het opstellen van een begroting en afrekening van alle activiteiten die door de desbetreffende commissie worden georganiseerd", hands the begroting to the penningmeester a week before promotion (two weeks before the price is announced for trips and weekends), and the afrekening "uiterlijk twee weken na de activiteit".
  - 7.6: "Alle begrotingen voor (commissie)activiteiten dienen voorafgaand aan de activiteit te worden goedgekeurd door de penningmeester. Activiteiten dienen te zijn goedgekeurd alvorens er uitgaven mogen worden gedaan voor de activiteit."
  - 7.7: trips and weekends carry their own "post onvoorzien" (€100 to €300), checked by the penningmeester and the RvF before the price goes out.
  - 8.1 and 8.2: declaraties are filed per activity ("Leden kunnen tot uiterlijk één maand na de activiteit declaraties voor deze activiteit indienen") and "Declaraties worden pas uitgekeerd na goedkeuring van de begroting van een activiteit."
  - The RvF section: the RvF "controleert de begrotingen en afrekeningen van activiteiten met een begroting van minimaal €500, zoals de reizen en weekenden".
  <https://svpap.nl/wp-content/uploads/2026/05/Financieel-Reglement.pdf>
- **A-Eskwadraat (Utrecht), Commissie Penningmeester handleiding:** "Een lopende commissie maakt een jaarbegroting én begrotingen per activiteit. Een eenmalige commissie, hoeft natuurlijk maar één begroting te maken." The year budget is divided over the activities ("Je verdeelt je budget over de activiteiten die je komend jaar van plan bent te organiseren"), and the afrekening per activity has a WVR and a balans; "Bij een afrekening van een activiteit komt het verlies uit het potje van de commissie". The activity budget therefore nests inside the commissie budget. All budgets need the hoofdpenningmeester's approval, and only then "mag een kaartverkoop worden gestart en worden declaraties uitbetaald." <https://www.a-eskwadraat.nl/Service/Intern/Handleidingen/Penningmeester/PenningmeesterHandleiding.pdf>
- **A-Eskwadraat, Declareren handleiding:** the paper declaratie form asks for commissie and activiteit. <https://www.a-eskwadraat.nl/Service/Intern/Handleidingen/declareren.pdf>
- **S.V. Sarphati (Amsterdam):** separate Excel templates "Begrotingsformat reguliere commissie" and "Begrotingsformat reis- of weekendcommissie". <https://www.svsarphati.nl/penningmeester-info.html>
- **Orca (Delft):** the commissie-penningmeester handbook covers balans, grootboeken and an "afrekening" in an Excel template. <https://orcawiki.nl/vereniging/commissies/fac/handleiding-voor-de-commissiepenningmeester-inleiding/>

Pattern: the unit that is budgeted, approved and settled ("afrekening") is the activity, inside a commissie whose year budget absorbs the activity's loss. The ALV report shows kosten, opbrengsten, resultaat, begroting and verschil per activity or per commissie. I found no association that reports an activity outside a commissie, except activities the bestuur itself runs, which appear under bestuur posts (PAP: "Commissieleden" for the commissie-opstartavond and bedankuitje, "Feesten" for an external gala, in the same report).

### 2.2 An activity across two boekjaren

- **USVV Odysseus '91, ALV III, 5 June 2026 minutes:** the treasurer explains a split result. "Mijn boekjaar begon op 1 juli, dat staat vast elk jaar. De merch ging open begin juni, dus die inkomsten in juni staan op jullie jaar, maar de uitgaven op mijn jaar. ... Het was eigenlijk de bedoeling dat de winst voor ons is. Het is nu opgesplitst." A member answers: "Ik dacht dat dit verzet zou worden in het boekhoudsysteem." The association uses Conscribo. <https://website.storage/Data/ODY/RTE/Bestanden/MenuItem/250/Notulen_ALV_III_-_5_juni_2026_1.pdf>
  This is the failure an activity layer must prevent: booking on the cash date splits one activity's income and costs over two boekjaren.
- **PAP, Financieel Jaarverslag 2024-2025, balans:** "Op 30-06-2025 staat er nog €1.271,52 open aan vooruitbetaalde kosten. Dit bedraagt de kosten voor de locatie van het introweekend 2025-2026 en borg van de locatie voor de constitutieborrel in september 2025." The deposit for next year's activity sits on the balance sheet and moves to the result in the year the activity happens. (URL above.)
- **NSAV 't Haasje (Nijmegen), Financieel jaarverslag 2024-2025:** the balans has "Vooruitbetaalde lasten €1.644,59" with the note "Deze bestaan uit kosten die al gedaan zijn voor het clubweekend dat in september zal plaatsvinden", and a line "Vooruit ontvangen baten €0,00". The earlier research holds the document text, but the earlier research did not record its URL and a search did not find it again, so treat this as unverified until the URL is found.
- **The law.** For a vereniging under BW 2 Titel 9 (only one with an onderneming above the thresholds of BW 2:360 lid 3): "De baten en lasten van het boekjaar worden in de jaarrekening opgenomen, onverschillig of zij tot ontvangsten of uitgaven in dat boekjaar hebben geleid" (BW 2:362 lid 5, vendored `docs/specs/wetten-overheid/BWBR0003045_2026-07-01_0.xml`, <https://wetten.overheid.nl/jci1.3:c:BWBR0003045&boek=2&titeldeel=9&artikel=362&z=2026-07-01&g=2026-07-01>). For every other vereniging BW 2:10 lid 1 and 2 only ask a balans and staat van baten en lasten from which "de rechten en verplichtingen kunnen worden gekend" (<https://wetten.overheid.nl/jci1.3:c:BWBR0003045&boek=2&titeldeel=1&artikel=10&z=2026-07-01&g=2026-07-01>); accruals are good practice there, and the corpus shows associations use them (PAP, Haasje).

### 2.3 Advance money, deposits and activity budgets (short)

- Deposits the vereniging pays for a later activity go on vooruitbetaalde kosten (PAP and Haasje, above; Kleio 2021 minutes on "Aanbetalingen voor de reizen", <https://kleio-amsterdam.nl/wp-content/uploads/Notulen-Overdrachts-ALV-13-10-2021-1.pdf>). Participants pay deposits and terms (Nieuw Nederlands Peil Reisreglement: "De deelnemers kunnen verplicht worden een aanbetaling te doen bij inschrijving", <https://nnpagina.nl/picture/Reisreglement.pdf>; PAP collects the studiereis in two incasso terms).
- The RGS code `BSchOpaNbi` (1210100, "Nog te betalen / vooruitontvangen bijdragen") fits fees received before the activity; OpenCash's default chart uses it only for contributie (1420) and has no account for participants' fees received in advance (`docs/research/default-chart-of-accounts.csv`).
- A btw-coded fee is taxed when received (Wet OB 1968 art. 13 lid 2, <https://wetten.overheid.nl/jci1.3:c:BWBR0002629&artikel=13&z=2026-01-01&g=2026-01-01>), independent of the activity.
- Activity budgets exist in practice (A-Eskwadraat, PAP, Sarphati; PAP minutes of 11 September 2024 mention "€100,- ... voor elke activiteit van de Accie", <https://27090518.fs1.hubspotusercontent-eu1.net/hubfs/27090518/Notulen%20WALV%2011%20september%202024%20definitief.pdf>). The owner decided (2026-12-16) that OpenCash's activity has no budget; the commissie budget stays the budget unit.

### 2.4 Activities not tied to a commissie

PAP books bestuur-run items (commissie-opstartavond, external gala, alumni) as bestuur posts under "Vereniging" and "Ontspannende avonden" without a commissie (jaarverslag above). OpenCash's rule that every result line carries a commissie with "Algemeen" as default covers this if a bestuur activity hangs under Algemeen, or under a commissie "Bestuur" if the vereniging makes one.

## 3. Recommendation for OpenCash

Owner decision (2026-12-16): an activity is a name under a commissie that a booking line can carry. It has no budget, no dates and no status of its own. The recommendation below covers only that shape.

The sources in section 2 support it: every association that works with activities places an activity inside one commissie (A-Eskwadraat: the loss of an activity comes "uit het potje van de commissie"; PAP: the commissiepenningmeester settles "alle activiteiten die door de desbetreffende commissie worden georganiseerd"), and the ALV wants kosten, opbrengsten and resultaat per activity. Section 1 shows the packages that nest do it as a child node of one axis, and none filters a second field by the first. OpenCash stores the child in its own column next to the commissie, with a composite foreign key, which gives the tree's guarantee while every line still names its commissie.

### 3.1 Data model

```sql
CREATE TABLE activiteiten (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    vereniging_id bigint NOT NULL DEFAULT current_vereniging() REFERENCES verenigingen,
    commissie_id bigint NOT NULL,
    name text NOT NULL,
    UNIQUE (vereniging_id, id),
    UNIQUE (vereniging_id, commissie_id, id),
    FOREIGN KEY (vereniging_id, commissie_id) REFERENCES commissies (vereniging_id, id)
);
-- plus ENABLE/FORCE ROW LEVEL SECURITY and the vereniging policy, as on every tenant table

ALTER TABLE journal_lines ADD activiteit_id bigint,
    ADD CONSTRAINT activiteit_needs_commissie CHECK (activiteit_id IS NULL OR commissie_id IS NOT NULL),
    ADD FOREIGN KEY (vereniging_id, commissie_id, activiteit_id)
        REFERENCES activiteiten (vereniging_id, commissie_id, id);
```

- **The composite foreign key guarantees the activity belongs to the line's commissie.** With PostgreSQL's default `MATCH SIMPLE`, a row with any null referencing column is not checked (<https://www.postgresql.org/docs/18/sql-createtable.html>, REFERENCES: "MATCH SIMPLE allows any of the foreign key columns to be null; if any of them are null, the row is not required to have a match in the referenced table"). So a line without an activity passes, and the `CHECK` stops a line that has an activity but no commissie. This is the same `(vereniging_id, …)` composite-key pattern the existing migrations use (`database/migrations/2026_12_16_082845_create_journal_entries_table.rs`).
- The existing `journal_line_commissie` BEFORE INSERT trigger fills Algemeen on a result line without a commissie. It runs before the foreign key check, so a line that names an activity of another commissie and no commissie is refused, as it should be.
- **Optional on every line,** result and balance. On a balance line (a deposit on Vooruitbetaalde kosten, fees received in advance) the activity keeps the activity's money traceable across the year end.
- **Moving an activity to another commissie** is refused once a line carries it: the foreign key on posted, immutable lines already refuses the update of `activiteiten.commissie_id` (no `ON UPDATE CASCADE`). Renaming is free; deleting is refused once used (foreign key). An unused activity can be deleted.
- **Name unique per commissie** is desirable, but if the name is encrypted (encryption-scope: text is encrypted per tenant) the database cannot enforce it; the app checks it. That is a question for the owner (3.6).
- **The layer is a setting of the vereniging,** `activiteiten_enabled boolean NOT NULL DEFAULT false` on `verenigingen` (4.5: "kan de vereniging een laag activiteiten aanzetten"). Off hides the select, the declaratie field and the report drill-down; it never touches posted lines. Turning it off with activities in use keeps their lines and the report column available to read, so history stays visible. Who may switch it: the penningmeester, like the other bookkeeping settings.
- **Open for later without a refactor:** a budget or dates later are one nullable column on `activiteiten` or an optional `activiteit_id` on the budget lines, because lines refer to the activity by id and nothing in the line or the foreign key depends on those fields.

### 3.2 Booking UI

- **A dependent select "Activiteit" directly under "Commissie"** in each booking line (in the line row when lines are a table), shown only when the layer is on. It lists the activities of the chosen commissie, "Geen activiteit" first, sorted by name; changing the commissie clears the activity. A commissie without activities shows the select disabled with "Geen activiteiten", or hides it.
- **Creating in place:** for whoever may create activities (3.4), the select ends with "Nieuwe activiteit…", which adds one to the line's commissie without leaving the booking (shadcn combobox with a create item; `ui-shadcn-base-ui.md`).
- **Te verwerken:** the proposal form for a bank line has the same Commissie and Activiteit pair.
- **Declaraties:** the indiener picks the commissie, then optionally an activity of that commissie (A-Eskwadraat's paper form already asks for both, section 2.1). The penningmeester can change it on approval, and the proposed booking (4.5 "Boeken van een declaratie") carries it on the cost line.
- **Long lists:** without a status, old activities stay in the select forever. A search box in the combobox keeps that workable for a few dozen per commissie; whether a later "archive" flag is wanted is a question (3.6).

### 3.3 Reports

- **Inside the Commissies report:** per commissie the rows kosten (lasten), opbrengsten (baten), saldo and the commissie budget, as now; when the layer is on, each commissie expands to its activities with baten, lasten and saldo, plus a row "Zonder activiteit" so the activity rows add up to the commissie total. This is PAP's ALV table (section 2.1). Budget comparison stays at commissie level, because activities have no budget.
- Clicking an activity opens its booking lines (same drill-down as the commissie rows).
- The report is per boekjaar, like the Commissies report; an activity whose lines fall in two boekjaren shows in both, each with that year's lines. The commissie-penningmeester and commissieleden see the activities of their own commissie as they see its budget (4.5).
- **Export:** XAF 4.0 `trLine` has two independent optional fields, `costID` (kostenplaats) and `projID` ("Verwijzing naar het project (i.p.v. kostensoort en kostendrager)"), both described in `basics` with `basicType` 02 and 04 (XAF 4.0.3 specification, <https://odb.belastingdienst.nl/wp-content/uploads/2025/04/XMLAuditfile-Financieel-XAF-v-4.0.3.zip>). The commissie goes to `costID` (ARCHITECTURE 4.11) and the activity to `projID`; XAF has no parent link, so the CSV export lists activities with their commissie.

### 3.4 Who creates activities

- **The penningmeester and anyone the bestuur lets book** create, rename and delete (unused) activities, in Instellingen > Commissies under each commissie and from the select.
- **The commissie-penningmeester:** the sources show the commissie-penningmeester drafting each activity's budget and afrekening (PAP FR 4.2; A-Eskwadraat) while the hoofdpenningmeester approves. With no budget in OpenCash's activity, the remaining act is naming it. Creating an activity is not a posting, so letting a commissie-penningmeester add activities to the own commissie does not conflict with 4.5 ("Boekt niet"). Recommendation: allowed for the own commissie when the vereniging has the commissie-penningmeester role on; the penningmeester can rename or delete. This is an owner decision (3.6).
- Declaratie indieners only pick existing activities.

### 3.5 Cross-year activities and advance money (short)

An activity has no boekjaar; its lines do. Deposits paid for next year's activity go on 1240 Vooruitbetaalde kosten, fees received before the activity on a vooruitontvangen account, each with the activity, and move to the result in the activity's year (PAP and Haasje do this; the Odysseus minutes show what goes wrong without it; BW 2:362 lid 5 requires it for a Titel 9 vereniging). The activity column makes these balance lines findable at the year end. Nothing in the minimal shape needs to change for it.

### 3.6 Questions for the owner

1. May a commissie-penningmeester add activities to the own commissie, or only the penningmeester (and other bookers)?
2. Off by default for a new vereniging (4.5 "kan aanzetten"): is that confirmed?
3. Should the activity name be encrypted like other tenant text? Then uniqueness per commissie is checked by the app, not the database.
4. Without a status, old activities stay in the select; is a later "archive" (hide from selects) wanted, or is a search box enough?
5. Where do bestuur activities go: under Algemeen, or a commissie "Bestuur" the vereniging makes?
6. Should the default chart get "Vooruitontvangen deelnemersbijdragen" (RGS `BSchOpaNbi`, as contributie uses) for fees received before the activity?
7. Should declaraties ever require an activity, or is it always optional?
