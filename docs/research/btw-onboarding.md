<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# How Dutch bookkeeping packages handle a customer's BTW status

Research date: 2026-12-14. Sources are public help pages, manuals and product pages only (no sign-ups). Every claim has a URL.

Confidence markers:
- **[confirmed]**: read on the vendor's own page or manual.
- **[snippet]**: seen only in a search-result summary of the vendor page. The page itself could not be loaded or did not show the text.
- **[3rd-party]**: from a non-vendor source.
- **[not found]**: searched, but no public source found.

Interpret **[not found]** as "no public documentation found". It does not mean the feature is missing.

---

## 0. Legal background (Belastingdienst)

These rules shape what any package needs to model.

- A stichting or vereniging is likely a btw-ondernemer if it regularly supplies goods or services for payment. Whether it aims to make a profit does not matter. **[confirmed]** https://www.belastingdienst.nl/wps/wcm/connect/bldcontentnl/belastingdienst/zakelijk/bijzondere_regelingen/stichtingen_en_verenigingen/omzet-en-btw
- A btw-ondernemer still files no btw-aangifte in two cases. Either its activities are vrijgesteld, or it uses the KOR. **[confirmed]** same URL.
- If unsure, the Belastingdienst points to its "check voor stichtingen en verenigingen". **[confirmed]** same URL, and https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/hulpmiddel-check-voor-stichtingen-en-verenigingen
- **Aangiftetijdvak** (maand, kwartaal or jaar) is set by the Belastingdienst, which informs you by letter. For a vereniging only kwartaal or maand apply; a yearly aangifte is open only to natural persons and partnerships of natural persons (Belastingdienst page `btw-aangiftetijdvak`, vendored). Monthly filing can be requested, or imposed after late filing. **[snippet]** https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/wijziging-aangiftetijdvak-btw
- **Btw-id vs omzetbelastingnummer** are two numbers. The btw-id is public and goes on invoices. The ob-nummer is used towards the Belastingdienst. For an eenmanszaak they differ: the ob-nummer is BSN + B + 2 digits. For other legal forms Moneybird uses the btw-id; the Belastingdienst page (`docs/specs/belastingdienst/pages/btw-id.html`) says nothing about the digits of a vereniging. **[confirmed]** https://www.moneybird.nl/helpcenter/nl/articles/207655-omzetbelastingnummer-voor-btw-aangifte
  - Consequence for verenigingen: the Belastingdienst page `btw-id` (vendored) says the two numbers differ for a zzp'er and names no difference for a vereniging.

---

## 1. Conscribo (vereniging- and stichting-specific)

- **When asked: later, in settings.** It is not asked at signup.
  - The setup wizard is at Instellingen > Inrichting > Administratie inrichten.
  - BTW appears in the setup guide as a financial item to configure, marked "(not in Conscribo Lite)".
  - The page does not say the wizard itself asks about BTW. **[confirmed]** https://www.conscribo.nl/handleiding/Conscribo_algemeen/Inrichting_en_beheer/de_administratie_inrichten.html/
- **How it is set up:**
  - An admin goes to Instellingen > Financiële instellingen > BTW and clicks to create the BTW-administratie ("Als u nog geen BTW administratie heeft, klikt u er op om de BTW administratie aanmaken").
  - Conscribo then asks *vanaf wanneer* (start date) and *hoe vaak u uw aangifte doet* (aangiftetijdvak).
  - Default tariff groups are created.
  - **[confirmed]** https://www.conscribo.nl/handleiding/Conscribo_boekhouding/Inrichting_en_beheer/Omzetbelasting__BTW_/omzetbelasting.html/
- **Existing bookings:** It is "geen probleem" to already have an administratie without BTW. Choose a start date from which you can book everything with BTW. **[confirmed]** same URL.
- **KOR:** The BTW settings reportedly include a KOR option ("Als u namelijk onder de kleine ondernemersregeling valt, dan kunt u dat hier instellen"). **[snippet]**, from search results over conscribo.nl; not seen on the fetched manual page.
- **Btw-id / ob-nummer, partial vrijstelling, VIES:** **[not found]**
- **Changing or removing later:** **[not found]**
- **Hidden when not BTW-plichtig: yes, in effect.**
  - BTW is opt-in. Once the administratie is set up for BTW, "Het boekingscherm is uitgebreid met BTW". **[confirmed]** https://www.conscribo.nl/handleiding/Conscribo_boekhouding/Financieel_gebruik/In_de_administratie_boeken/werken_met_btw.html/
  - The "Omzetbelasting module" is "Nee" in Lite and "Ja" in the full package. **[confirmed]** https://www.conscribo.nl/probeer-of-abonneer/
  - Marketing copy: use it "als je organisatie btw-plichtig is". **[confirmed]** https://www.conscribo.nl/werken-met-btw/
- **Filing:** Conscribo drafts the aangifte, and you copy the figures over when filing with the Belastingdienst ("neemt de gegevens over bij het indienen"). **[confirmed]** https://www.conscribo.nl/btw-administratie/
  - This suggests no direct submission. That is inferred from the wording.

## 2. e-Boekhouden.nl (has a vereniging/stichting offering)

- **When asked:** **[not found]**. The public help pages found do not describe the signup flow or the BTW settings screen.
- **Option to switch off BTW:** The vereniging/stichting function list includes "Optie voor uitzetten btw-verplichting" and "Aangifte per maand, kwartaal of jaar". **[confirmed]** https://cdn.e-boekhouden.nl/handleiding/Factsheet_verenigingen-stichtingen.pdf (PDF, text extracted locally)
  - Where the option lives, and what it hides: **[not found]**
- **Settings location:**
  - Some BTW options sit under Beheer > Inrichting > Instellingen. One example is Btw-codes > "Uitgebreide Btw-codes gebruiken", which ICP filing requires.
  - The aangifte flow is Boekhouden > Aangiftes > Btw-aangifte, where you select the period.
  - **[confirmed]** https://cdn.e-boekhouden.nl/handleiding/handleiding_boekhoudpakket.pdf (p.18–19)
- **KOR:** There is no KOR switch in the manual. You adjust rubriek 5d manually in the "Voorgestelde aangifte" column. **[confirmed]** same PDF, p.18.
- **VIES-style check:** Yes, for **relations**. Entering a relation's OB-nummer gives an instant green tick or red cross, foreign numbers included. **[confirmed]** same PDF, p.19–20.
  - A check on the customer's own number: **[not found]**
- **Changing later / effect on bookings:** **[not found]**

## 3. Moneybird

- **When asked: settings, not signup.**
  - A new administratie "starts empty". Company details are filled in afterwards under Instellingen. **[snippet]** https://www.moneybird.nl/helpcenter/nl/articles/207449-nieuwe-administratie-toevoegen
  - Legal form comes from the KvK number and cannot be set manually. **[confirmed]** https://www.moneybird.nl/helpcenter/nl/articles/208062-rechtsvorm-in-moneybird
  - A vereniging without a KvK number enters its details by hand and gets no category set based on legal form. **[confirmed]** same URL.
- **What is asked, under Instellingen > Bedrijf > Bedrijfsgegevens:**
  - A btw-nummer, or the checkbox "Bedrijf heeft geen btw-identificatienummer".
  - A KOR option.
  - The changelog (16 Feb 2026) adds that if you are registered for the KOR, you set it here. **[confirmed]** https://www.moneybird.nl/helpcenter/nl/articles/207666-kleineondernemersregeling-kor ; https://www.moneybird.nl/changelog/instelling-voor-kleine-ondernemersregeling-kor/
  - Search summaries also mention options "Vrijgestelde branche of beroep" and "Omzet beneden drempelbedrag" in the same place. **[snippet]** (same helpcenter KOR article). The fetched copy did not show them.
- **Aangiftetijdvak:** Instellingen > Boekhouding > Aangiftetijdvak, with maand, kwartaal or jaar. **[snippet]** https://moneybird.nl/artikelen/btw-aangifte-doen
  - Monthly filing was added later. After filing one month of a quarter monthly, a quarterly return for that quarter is no longer possible. **[snippet]** https://www.moneybird.nl/blog/maandelijkse-btw-aangifte/
- **Ob-nummer:** Asked only when filing (Btw-aangiftes > Nieuwe aangifte indienen), and only for an eenmanszaak.
  - Moneybird detects if you entered a btw-id instead of an ob-nummer, and checks against VIES.
  - For a BV and similar legal forms it uses the btw-id from Bedrijfsgegevens.
  - **[confirmed]** https://www.moneybird.nl/helpcenter/nl/articles/207655-omzetbelastingnummer-voor-btw-aangifte
- **VIES validation: yes, the strongest of all packages.**
  - The owner first verifies the company once, by ID check in the app or by a letter with a code to the KvK address. Moneybird then verifies the btw-nummer automatically.
  - The verification address must match VIES.
  - It is required before filing from Moneybird. Open verifications expire after 14 days.
  - **[confirmed]** https://www.moneybird.nl/helpcenter/nl/articles/207430-verificaties-voor-btw-aangifte
  - If the btw-nummer changes, a new company verification is needed. **[snippet]** https://www.moneybird.nl/helpcenter/nl/articles/753778-nieuw-btw-identificatienummer
- **Effect on existing bookings:** Deactivating a tariff keeps all existing bookings. It only blocks new use, and unused tariffs can be deleted. **[confirmed]** KOR article above.
- **Hidden when not BTW-plichtig: partly.**
  - KOR makes "Btw vrijgesteld" the auto-selected rate, adds "Vrijgesteld van btw" to invoices, and offers separate "KOR" reverse-charge rates. **[confirmed]** KOR article.
  - Whether the btw-aangifte menu is hidden: **[not found]**
- **Plan gating:** Filing via Moneybird needs the Start plan or higher, plus verification. **[snippet]** https://helpcenter.moneybird.nl/nl/articles/223650-de-btw-aangifte-indienen

## 4. SnelStart (12 desktop, Web, Polaris)

- **When asked: settings.**
  - SnelStart 12: Administratie > Instellingen > Basisgegevens, tab Boekhouding, field "Periode btw-aangifte".
    - Options are maand, kwartaal or jaar, "afhankelijk van wat je met de Belastingdienst hebt afgesproken". The default is per kwartaal.
    - The page says that for a new administratie "dien je een aantal belangrijke instellingen te maken" on this tab, so it is part of initial setup. It is not a signup question.
    - **[confirmed]** https://kennisplein.snelstart.nl/klanten/s/article/basisgegevens-tabblad-boekhouding
  - Polaris: gear icon > Basisinstellingen > tab Aangiftes > "Periode btw-aangifte". **[snippet]** https://kennisplein.snelstart.nl/snelstartpolaris/lego-hoe-doe-ik-de-btw-aangifte
- **Other fields:**
  - Periode ICP-aangifte (from the inKaart plan).
  - Btw-nummer fiscale eenheid (from the inZicht plan).
  - **[confirmed]** basisgegevens URL.
  - A field for the customer's own btw-id or ob-nummer is not described on that page: **[not found]**
- **Not BTW-plichtig / KOR: one checkbox.**
  - In SnelStart Web: bedrijfsgegevens wijzigen > "Ik ben vrijgesteld van btw". The page says "Het doen van de btw aangifte is nu geblokkeerd".
  - Polaris has a switch "Vrijstellen van btw" on the Aangiftes tab. **[snippet]**
  - Invoices carry no BTW only when articles are linked to the omzetgroep "Vrijgesteld btw", which uses ledger accounts with function 0. The checkbox alone does not re-map revenue.
  - **[confirmed]** https://kennispleinweb.snelstart.nl/nl/kleineondernemersregeling-instellen-in-snelstart-web
- **Changing later / mid-year:**
  1. Untick the box.
  2. Re-link articles to omzetgroepen with BTW.
  3. "Indienen" each earlier quarter as "Buiten SnelStart om aangegeven" until you reach the return you actually need to file.
  - Going the other way (btw-plichtig to vrijgesteld) needs new ledger accounts, because an account's function cannot be changed. Only SnelStart 12 can create them.
  - **[confirmed]** same URL.
- **VIES on own number:** **[not found]**
- **Hidden when exempt:** The aangifte is **blocked**, not hidden. **[confirmed]** same URL.

## 5. Twinfield (Wolters Kluwer, accountant-oriented)

- **When asked: per-administratie settings.**
  - Path: Instellingen > Administratie-instellingen > tab Belasting.
  - The page urges you to fill this in "vooraf correct en zo volledig mogelijk" for a new administratie, because some fields lock once bookings exist.
  - **[confirmed]** https://taasupportportal.wolterskluwer.com/nl/nl-nl/artikel/administratie-i-3041034
- **Fields:**
  - Aansprakelijke entiteit: country code (derived from the address), btw-nummer (stored without the "NL" prefix), btw-identificatienummer (optional, "alleen verstrekt aan eenmanszaken"), name and phone.
  - Optional Intermediair and Servicebureau.
  - Standaardpoort.
  - Whether concept bookings are included in the aangifte.
  - Fiscale eenheid.
  - Btw-aangiftetijdvak and ICP-aangiftetijdvak (maandelijks, kwartaal or jaarlijks).
  - Regeling is always factuurstelsel and cannot be changed.
  - **[confirmed]** same URL.
- **Country code must match the btw-nummer** for digital filing. **[confirmed]** https://www.wolterskluwer.com/nl-nl/solutions/tax-accounting-software/content-suite/productblog/5-tips-om-makkelijk-btw-aangifte-te-doen-vanuit-twinfield
- **Btw-plichtig yes/no toggle, KOR, partial vrijstelling, VIES on own number, hiding BTW:** **[not found]**

## 6. Exact Online

Public, official Exact Online documentation on an administratie-level BTW switch was **not found**. What exists:

- **Frequentie (Btw-aangifte):** Administratienaam > Instellingen, tab Financieel, section Belasting. Options are maand, kwartaal or jaar, as granted by the Belastingdienst. **[3rd-party]** https://thredfi.com/nl/kennisbank/btw-aangifte-exact-online/ (dated 16 Nov 2026)
  - Same source: changing a btw-code makes Exact Online adjust all bookings in open periods. To change a tariff, add a new rate rather than overwrite the old one. **[3rd-party]**
- **BTW codes:** You can delete a code only if no transaction has used it. Otherwise you block it with the "Blocked" checkbox. **[snippet]** https://support.exactonline.com/community/s/article/All-All-HNO-Task-financial-masterdata-finmd-crtedtlnkvatcodest?language=nl_NL
- **Exact Compact+ (a different Exact product, 2020 doc) shows a hard rule:**
  - BTW registration is switched on or off under Grootboekinstellingen. That is possible "alleen wanneer er geen onverwerkte boekingen in uw administratie aanwezig zijn".
  - The own BTW-nummer is entered in Administratie-instellingen and must be set "alvorens u kunt starten met boeken".
  - **[confirmed for Compact+, not for Exact Online]** https://productupdates.exact.com/docs/DocView.aspx?DocumentID=%7B59c8a241-7e53-4f47-b350-4162056bbc44%7D
- **Signup questions, VIES, hiding:** **[not found]**

## 7. Yuki (now Nmbrs Accounting)

- **Who sets it: the accountant, not the entrepreneur.**
  - It is set in the administration profile on the **Taxes** tab.
  - It records whether the business is VAT-liable, who prepares and sends the VAT return, and the frequency of the VAT return and the ICP declaration.
  - The entrepreneur sees the result under My domain, in the column "VAT return by".
  - **[confirmed]** https://support.accounting.nmbrs.com/en/faq/financials-faq/as-an-entrepreneur-can-i-file-my-own-vat-return (redirected from support.yuki.nl)
- **KOR, partial vrijstelling, VIES, changing later:** **[not found]**

## 8. Reeleezee (Exact)

Its support pages did not render (Salesforce "CSS Error"), and reeleezee.nl refused the TLS connection. Everything here comes from search summaries. **[snippet]**

- **Settings path:** Belastingen > Instellingen Belastingen > tab Opgaves/aangiften > Aangifte omzetbelasting. You check the identification number and the aangifteperiode there, and choose the aangiftemethode. https://www.reeleezee.nl/startgids-btw-aangifte-vanuit-reeleezee-versturen/
- **Changing the period:** After saving, a dialog asks whether the change starts at the next new tijdvak or on a chosen date. That date may not fall inside an aangifte already marked "aangegeven" or "betaald". https://support.reeleezee.nl/s/article/BTW-aangifte-periode-wijzigen
  - **This is the best "change later" UX found.**
- **KOR (2020 article):** After written KOR confirmation, you book with a 0% vrijgesteld tariff and stop filing. https://www.reeleezee.nl/kennisbank/artikel/omgaan-met-kor-regeling/

## 9. Davilex Pro (desktop, now Visma)

Source for this section: the manual, v1.3, text extracted locally. https://download.vismasoftware.nl/Davilex/Handleidingen/Handleiding-Davilex-Pro.pdf **[confirmed]**

- **When asked: at creation.** The "wizard Nieuwe administratie" asks whether to keep a BTW-administratie and, if so, the tijdvak. Its last step also asks the ICP tijdvak. (§5.2, §6.x)
- **Changing later:**
  - **Turning BTW on later is possible**, via Administratiebeheer > tab Algemeen > "BTW-administratie voeren met BTW-aangifte per [maand/kwartaal/jaar]".
  - **It is irreversible:** "heeft u er eenmaal voor gekozen om een BTW-administratie te voeren, dan is deze keuze definitief en kan niet meer ongedaan gemaakt worden." (§28.4.1)
  - **Changing the tijdvak** is allowed only after closing the last aangifte, and "alleen indien de Belastingdienst u hiertoe toestemming heeft verleend". (§5.2.1)
- **KOR:** Handled as a manual rubriek inside the "BTW-aangifte afsluiten" wizard. (§5.4.1)
- **VIES:** **[not found]**

## 10. Reference point: AFAS SB (small-business product, not vereniging-specific)

Included because it has the clearest documented model for switching to exempt.

- **One function, "Btw/ICP-aangifte instellen":**
  - Type: Btw-plichtig or Btw-vrijgesteld.
  - Exemption reason: KOR or "Vrijgestelde activiteiten". With KOR, SB warns at €16,000 turnover.
  - Aangifte period: maand, kwartaal or jaar. ICP: maand or kwartaal.
  - **[confirmed]** https://help.afas.nl/help/NL/SB/124902.htm
- **Effective from save:** "De wijziging gaat in vanaf het moment dat je opslaat." Before switching, send all open aangiften and ICP. To correct an old period, first set the setting back to how it was then. **[confirmed]** same URL, and https://help.afas.nl/help/NL/SB/134766.htm
- **When exempt:**
  - No aangiften are generated, and those from the activation period on are removed in the background.
  - Sales invoices carry no BTW.
  - Purchase VAT is booked into cost.
  - Views such as "Journaalposten inclusief btw" and BTW columns are **hidden**.
  - Reversing the exemption restores both.
  - **[confirmed]** https://help.afas.nl/help/NL/SB/134766.htm
- **AFAS Profit (enterprise product):**
  - It has an environment-level "algehele btw-vrijstelling" that suppresses BTW features, and states "Als je een stichting of vereniging bent, dan geldt geen btw-plicht". That is an oversimplification compared with the Belastingdienst page in §0.
  - It cannot be used with e-facturen. Pro-rata (partial) organisations must not use it.
  - **[confirmed]** https://help.afas.nl/Help/nl/se/Fin_Config_VatIct_Exmpt.htm

## 11. ClubCollect / Congressus

No public documentation was found on a BTW-status setting in either product. **[not found]**

---

## Comparison table

| Package | Asked at signup? | Where later | Fields | Change later | VIES on own btw-id | BTW UI hidden if not plichtig |
|---|---|---|---|---|---|---|
| Conscribo | No | Instellingen > Financiële instellingen > BTW (opt-in "aanmaken") | start date, aangiftetijdvak, KOR [snippet] | not documented | not found | Yes: booking screen gets BTW only after setup; Lite has no module |
| e-Boekhouden | not found | Beheer > Inrichting > Instellingen | tijdvak; "uitzetten btw-verplichting" | not documented | not found; relation OB-nummers checked live | not documented |
| Moneybird | No (empty admin; KvK lookup) | Bedrijfsgegevens + Boekhouding > Aangiftetijdvak | btw-id or "geen btw-id", KOR, (vrijgestelde branche) [snippet], tijdvak; ob-nummer at filing for eenmanszaak | yes; deactivated rates keep bookings | **Yes**, after company verification, address must match VIES | partly (rates, invoice text); aangifte hiding not documented |
| SnelStart | No (setup step on Basisgegevens) | Basisgegevens / Bedrijfsgegevens | tijdvak, ICP tijdvak, "Ik ben vrijgesteld van btw" | yes, manual catch-up of earlier quarters | not found | aangifte **blocked** |
| Twinfield | No (admin settings, "vooraf" advised) | Administratie-instellingen > Belasting | btw-nummer, btw-id (eenmanszaak), tijdvak, ICP tijdvak, fiscale eenheid | some fields lock after bookings | not found | not found |
| Exact Online | not found | Instellingen > Financieel > Belasting [3rd-party] | frequentie | codes blockable; Compact+ cannot toggle BTW with unprocessed bookings | not found | not found |
| Yuki/Nmbrs | No; accountant sets | Admin profile > Taxes | liable, who files, VAT and ICP frequency | not documented | not found | not found |
| Reeleezee | not found | Instellingen Belastingen | btw-id, tijdvak, method | yes, effective "next tijdvak" or a date, not inside filed periods [snippet] | not found | not found |
| Davilex Pro | **Yes**, new-admin wizard | Administratiebeheer | BTW yes/no, tijdvak, ICP tijdvak | off to on allowed, **irreversible**; tijdvak only after closing the last aangifte | not found | implied (BTW optional at creation) |
| AFAS SB | not found | Btw/ICP-aangifte instellen | plichtig/vrijgesteld + reason (KOR / vrijgestelde activiteiten), tijdvak | yes, effective from save; revert to fix old periods | not found | **Yes**: views and columns hidden, returns removed |

## Gaps / could not confirm

- Signup forms: none of the vendors publish what their registration form asks, and no sign-ups were made.
  - The Conscribo and Moneybird docs indicate BTW is configured after account creation.
  - Davilex is the only package documented to ask in the creation wizard.
- Partial (gemengde/pro-rata) vrijstelling as a status setting: no package documents it as such. AFAS Profit says pro-rata users must *not* use the exemption toggle.
- VIES checks on the customer's own number: documented only for Moneybird.
- Exact Online's admin-level BTW toggle: only third-party and Compact+ sources were found.
- Reeleezee: snippets only. e-Boekhouden: the location and behaviour of the BTW switch are undocumented.
