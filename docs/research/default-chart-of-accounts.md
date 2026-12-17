<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Default chart of accounts (standaard rekeningschema)

The curated default that issue #33 asks for: 86 accounts, of which 73 are on when a new studie- or studentenvereniging starts and 13 are one click away. The owner agreed to the list on 2026-12-15 and set the on and off split the same day after a study of the jaarverslagen of 11 verenigingen (docs/ARCHITECTURE.md 4.8). `docs/research/default-chart-of-accounts.csv` holds the same rows as data.

## Sources and method

- **RGS version:** Referentie Grootboekschema 3.9, "Definitieve versie RGS 3.9 op basis van NT21-FT21", sheet `Totaal-RGS3.9-def` of the cached workbook `.vendor-cache/sbr-nt/Definitieve_versie_RGS_3.9.xlsx`. Every code, referentienummer, omschrijving (the "Omschrijving (verkort)" column) and D/C in the tables is checked against that sheet by `scripts/rgs/check-default-chart.py`. The workbook is cache only; issue #30 adds its fetch script.
- **Owner rules applied:** 4-digit numbers, first digit is the rubriek (0 vaste activa, eigen vermogen and voorzieningen; 1 kas, bank, vorderingen, schulden; 2 tussenrekeningen; 3 voorraad; 4 all costs by nature; 7 only inkoopwaarde; 8 opbrengsten; 9 financial items and vpb), groups per hundred, accounts per ten. Commissies are a dimension on the line, never an account, so gala, lustrum, studiereis, symposium and borrels have no account of their own: their costs sit in 4 by nature and their income in 8100 with the commissie as dimension.
- **Bookable level:** RGS has five levels (1 balans/W&V, 2 hoofdrubriek, 3 rubriek, 4 rekening, 5 mutatie or detail). The list books only on level 4 or 5. A W&V code is always a leaf. A balans code sits at level 4, the rekening; its level-5 children are mutatie codes (beginbalans, investeringen, afschrijvingen, toevoegingen, resultaatbestemming) that a posting line can carry for the verloopoverzicht. The workbook's own Recap sheet describes mapping at level 4 by dropping level 5 ("Ik wil gaan afkoppelen op niveau 4").
- **Categorial layout:** the baten en lasten follow the categoriale indeling (`WBed`, ARCHITECTURE 4.8). The functional codes (`WVkf`, `WAkf`) are not used, even where one reads well (`WVkfVkfEve` "Kosten evenementen en bijeenkomsten"), because mixing them breaks the categorial totals.
- **Same RGS code on more accounts:** allowed by RGS (own numbering and descriptions, the reference code is the link). The list does it where the vereniging wants a separate line the RGS tree does not split (4300 Drukwerk and 4310 Almanak; 4600 Bankkosten and 4610 Mollie-kosten; 7000 to 7020 inkoop).
- **On by default:** the column Standaard aan says whether a new vereniging starts with the account (`ja`) or enables it with one click (`nee`). 86 rows, 73 on.
- **Visibility:** the column Voorwaarde says when an account that is on shows: `altijd`, `btw-plichtig` (btw status from 4.7), `vpb-plichtig`, `voorraad` (the vereniging keeps stock), `boekverkoop` (the vereniging sells books; enabling it turns 7020 and 8430 on). 64 accounts show to a vereniging without btw, vpb or stock.

### Selections in RGS 3.9: none for verenigingen

The workbook's selection columns are `Basis`, `Uitgebr`, `EZ/VOF`, `ZZP`, `WoCo`, `Zorg`, then the filters `Inactief`, `BB`, `Agro`, `WKR`, `EZ/VOF`, `BV`, `WoCo`, `Zorg`, `Bank`, `OZW-Coop-Sticht-FWO`, `Afrek syst`, `Nivo5`, `Uitbr5`, `Stichting`, `OZW`, `FWO`, `Coop`. There is no vereniging selection; the record in ARCHITECTURE 4.8 is right. The closest is `OZW` (onderneming zonder winstoogmerk, 51 codes per the Recap sheet), which carries the codes a vereniging needs that MKB lacks: `BEivBerBer` Bestemmingsreserve, `WOvbSgbBvl` Bijdragen van leden, `WOvbLpdLpdDnb` Deelnemersbijdragen, `WOvbSpdSpd` Sponsorbijdragen. The word "vereniging" occurs in seven omschrijvingen, of which only `BEivSevVnk` Verenigingskapitaal (0509060) is about the entity itself; it has no selection flag at all.

Thirteen codes in the list are absent from the `MKB-RGS3.9-def` sheet (the RGS MKB subset), among them contributie, donaties, deelnemersbijdragen, sponsoring, the subsidies, the bestemmingsreserve, the continuïteitsreserve and the bestemmingsfonds. OpenCash must therefore load the full `Totaal` sheet, not the MKB subset.

### The Mollie-saldo

The Mollie-saldo is a claim on Mollie, an elektronischgeldinstelling, until the payout reaches the bank. It is no liquide middel (BW 2:372 lid 1; Wft art. 3:29c lid 2), so it sits under the vorderingen on `BVorTusTon` Tussenrekeningen ontvangsten (1105900), with the omslagcode `BSchTusTon` (1228000) for a negative balance (docs/ARCHITECTURE.md 5.1, owner 2026-12-15). `BLimKru` is a level-3 rubriek and cannot be booked on.

### Prior art (evidence only)

No published vereniging- or studentenvereniging-specific rekeningschema with RGS codes turned up: searches for e-Boekhouden, SnelStart, Twinfield and AFAS vereniging templates and for penningmeester handbooks returned general schemes only.

- AFAS, "Rekeningschema voorbeeld", the 4-digit decimal layout with 8000-series omzet: <https://help.afas.nl/help/NL/SE/Fin_Config_Ledger_Exampl.htm>
- Congressus, "Je verenigingsfinanciën op orde", book contributie, event income and other income apart: <https://www.congressus.nl/artikel/je-vereningsfinancien-op-orde>; "Hoe bepaal je de contributie", studie- en studentenverenigingen innen jaarlijks of eenmalig vooraf: <https://www.congressus.nl/artikel/hoe-bepaal-je-de-contributie-van-je-vereniging>
- Sportvisserij Nederland, IB 43 jaarrekening, an exploitatie with contributie, donaties, loterijen, subsidie and advertenties as separate lines: <https://sportvisserijnederland.nl/files/ib_43_2024_jaarrekening-pdf_8573.pdf>
- Rabobank, "Begroten en kascommissie", a yearly transfer to a reserve for a large future expense: <https://www.rabobank.nl/bedrijven/groei/ondernemers/verenigingen-en-stichtingen/begroten-kascommissie>
- GBNED, "Voorstel boekingsdimensies in RGS MKB" (cited in ARCHITECTURE 4.8 for rubriek 7 as inkoopwaarde): <https://www.boekhoudplaza.nl/upload/boekhoudplaza/rgs/RGSMKB_2023_Hoe_verder_Voorstel_V02.pdf>
- Den Haag, "Handboek Sportief in Balans", contributie and kantine as separate income lines (the PDF refused automated fetching; seen through the search snippet only): <https://denhaag.nl/wp-content/uploads/2020/08/Handboek-Sportief-in-Balans.pdf>

## How the lustrum reserve is recorded

An addition to a bestemmingsreserve is resultaatbestemming, never a cost, so it does not appear in rubriek 4 and does not lower the result. RGS has the mutatie codes for it under `BEivBerBer` (0505020): `.01` Beginbalans, `.02` Toevoegingen (`BEivBerBerTad`), `.03` Onttrekkingen (`BEivBerBerOad`), `.04` Resultaatbestemming (`BEivBerBerAvh`). The general reserve has `BEivOvrAlrAvh` (0506001.03, Allocatie van het resultaat).

1. During the year, lustrum costs are booked on 4000 to 4090 by nature with the commissie "Lustrum" as dimension. The reserve does not move.
2. At year end the result (say 3.000 surplus) moves to 0590 Resultaat boekjaar.
3. After the ALV approves the board's proposal (BW 2:48 lid 1: the bestuur submits the balans and staat van baten en lasten to the ALV for approval; the statuten decide who allocates the result), one entry allocates it:
   - debit 0590 Resultaat boekjaar 3.000
   - credit 0510 Bestemmingsreserve lustrum 2.000, line mutatie `BEivBerBerAvh`
   - credit 0500 Algemene reserve 1.000, line mutatie `BEivOvrAlrAvh`
4. In the lustrum year the costs again go through rubriek 4 and the result is negative; the allocation then withdraws: debit 0510 with mutatie `BEivBerBerOad`, credit 0590.

The verloopoverzicht of eigen vermogen in the jaarrekening is the sum per level-5 mutatie code, which is why a posting line on a balans account carries one.

## The list

### Rubriek 0: vaste activa, eigen vermogen en voorzieningen (9, 6 on)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Standaard aan | Toelichting |
|---|---|---|---|---|---|---|---|---|---|---|
| 0100 | Inventaris | Furniture and equipment (cost) | BMvaBeiVvp | 0215010 | Verkrijgings- of vervaardigingsprijs | B | D | altijd | ja | Bar, kamer and stage equipment above the capitalisation threshold; BW 2:366 materiële vaste activa |
| 0110 | Afschrijving inventaris | Accumulated depreciation equipment | BMvaBeiCae | 0215020 | Cumulatieve afschrijvingen en waardeverminderingen | B | C | altijd | ja | Contra account of 0100; yearly charge on 4700 |
| 0500 | Algemene reserve | General reserve | BEivOvrAlr | 0506001 | Algemene reserve | B | C | altijd | ja | Free equity of the vereniging; result is allocated here (mutatie BEivOvrAlrAvh) |
| 0510 | Bestemmingsreserve lustrum | Earmarked reserve lustrum | BEivBerBer | 0505020 | Bestemmingsreserve | B | C | altijd | ja | Board-earmarked part of equity; additions via resultaatbestemming (BEivBerBerAvh), never a cost |
| 0520 | Bestemmingsreserve overig | Earmarked reserve other | BEivBerBer | 0505020 | Bestemmingsreserve | B | C | altijd | ja | Other reserve the bestuur or ALV earmarks (BW 2:373 lid 1); resultaatbestemming, never a cost |
| 0530 | Continuïteitsreserve | Continuity reserve | BEivOvrCor | 0506006 | Continuïteitsreserve | B | C | altijd | nee | Buffer kept apart from the algemene reserve; most verenigingen keep the buffer in 0500 with a floor setting |
| 0540 | Bestemmingsfonds | Earmarked fund | BEivBefBef | 0507020 | Bestemmingsfondsen | B | C | altijd | nee | Money a third party gave for a set purpose |
| 0590 | Resultaat boekjaar | Result for the year | BEivOreRvh | 0506020 | Resultaat van het boekjaar | B | C | altijd | ja | Holds the closed year's result until the ALV approves the resultaatbestemming |
| 0600 | Voorziening groot onderhoud | Provision for major maintenance | BVrzOvzVvg | 0703010 | Voorziening voor groot onderhoud | B | C | altijd | nee | BW 2:374 lid 1 second sentence; dotatie on 4710; a lustrum is never a voorziening |

### Rubriek 1: kas, bank, vorderingen en schulden (21, 18 on)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Standaard aan | Toelichting |
|---|---|---|---|---|---|---|---|---|---|---|
| 1000 | Kas | Cash | BLimKasKas | 1001010 | Kas | B | D | altijd | ja | Cash box, incl. bar cash (no separate barkas); a commissie's own kas is a second Kas account linked to it |
| 1100 | Bank | Bank current account | BLimBanRba | 1002010 | Rekening-courant bank | B | D | altijd | ja | Every bank account is the vereniging's, also one linked to a commissie (ARCHITECTURE 4.5); one account per IBAN |
| 1110 | Spaarrekening | Savings account | BLimBanSpa | 1002070 | (Bedrijfs)spaarrekening | B | D | altijd | ja | Savings, often where the lustrum reserve is kept |
| 1120 | Depositorekening | Deposit account | BLimBanDep | 1002030 | Depositorekening | B | D | altijd | nee | Fixed-term deposit; interest on 9010 |
| 1200 | Debiteuren | Trade receivables | BVorDebHad | 1101010 | Handelsdebiteuren nominaal | B | D | altijd | ja | Sponsors, partners and other non-members |
| 1210 | Debiteuren leden | Member receivables | BVorOvrLek | 1103180 | Ledenrekeningen | B | D | altijd | ja | Open contributie and activity invoices of leden (Congressus invoices) |
| 1220 | Nog te ontvangen subsidies | Subsidies receivable | BVorTskTvs | 1103060 | Te vorderen overige subsidies | B | D | altijd | ja | Granted subsidy not yet paid at year end |
| 1230 | Nog te ontvangen bedragen | Accrued income | BVorOvaOoa | 1104060 | Overige overlopende activa | B | D | altijd | ja | Other income earned but not yet received |
| 1240 | Vooruitbetaalde kosten | Prepaid expenses | BVorOvaVan | 1104240 | Vooruitbetaalde andere kosten | B | D | altijd | ja | Deposits on next year's venues, travel and gala |
| 1250 | Waarborgsommen | Deposits paid | BVorOvrWbs | 1103010 | Waarborgsommen | B | D | altijd | nee | Borg paid to a landlord or venue |
| 1260 | Rekening-courant bestuursleden | Current account board members | BVorOvrRcb | 1103140 | Rekening-courant bestuurders | B | D | altijd | nee | Advances to and from board members; RGS has a separate credit code BSchOvsRcb |
| 1400 | Crediteuren | Trade payables | BSchCreHac | 1203010 | Handelscrediteuren nominaal | B | C | altijd | ja | Supplier invoices |
| 1410 | Te betalen declaraties | Expense claims payable | BSchOvsLed | 1209145 | Ledenrekeningen | B | C | altijd | ja | Approved declaraties of leden awaiting payment (ARCHITECTURE 4.5) |
| 1420 | Vooruitontvangen contributie | Contributions received in advance | BSchOpaNbi | 1210100 | Nog te betalen  / vooruitontvangen bijdragen | B | C | altijd | ja | Contributie for a later boekjaar; matches the September to August year (4.9) |
| 1425 | Vooruitontvangen deelnemersbijdragen | Participant fees received in advance | BSchOpaNbi | 1210100 | Nog te betalen  / vooruitontvangen bijdragen | B | C | altijd | ja | Inleg for an activity in a later boekjaar (ARCHITECTURE 4.5) |
| 1430 | Vooruitontvangen subsidies | Subsidies received in advance | BSchOpaVsu | 1210300 | Vooruitontvangen subsidies | B | C | altijd | ja | Subsidy received for a later period or not yet spent |
| 1440 | Nog te betalen kosten | Accrued expenses | BSchOpaNtb | 1210020 | Nog te betalen andere kosten | B | C | altijd | ja | Costs of this year invoiced next year |
| 1450 | Ontvangen borg | Deposits received | BSchOvsWaa | 1209135 | Waarborgsommen | B | C | altijd | ja | Borg received from leden or renters (keys, materiaal) |
| 1600 | Te betalen btw | VAT payable | BSchBepBtw | 1205010 | Te betalen Omzetbelasting | B | C | btw-plichtig | ja | Output VAT; the aangifte rubriek comes from the btw code per line (4.8) |
| 1610 | Te vorderen btw | Input VAT | BSchBepBoo | 1205027 | 5b Voorbelasting | B | D | btw-plichtig | ja | Voorbelasting, rubriek 5b; Wet OB 1968 art. 15 |
| 1650 | Te betalen vennootschapsbelasting | Corporate income tax payable | BSchBepVpb | 1207010 | Te betalen vennootschapsbelasting | B | C | vpb-plichtig | ja | Only when the vereniging drives an onderneming (Wet Vpb 1969 art. 2 lid 8) |

### Rubriek 2: tussenrekeningen (4, 4 on)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Standaard aan | Toelichting |
|---|---|---|---|---|---|---|---|---|---|---|
| 2000 | Kruisposten | Money in transit | BLimKruSto | 1003010 | Stortingen onderweg | B | D | altijd | ja | Transfers between own accounts and cash deposits on the way |
| 2010 | Mollie-saldo | Mollie balance | BVorTusTon | 1105900 | Tussenrekeningen ontvangsten | B | D | altijd | ja | Claim on Mollie (e-money institution) until the payout reaches the bank; vorderingen, not liquide middelen (BW 2:372 lid 1, Wft 3:29c lid 2); omslagcode BSchTusTon when negative |
| 2020 | Pinbetalingen onderweg | Card payments in transit | BLimKruPib | 1003020 | PIN betalingen | B | D | altijd | ja | Bar pin terminal settlements (SumUp, Zettle and the like) |
| 2100 | Nog te verwerken | Suspense (unresolved items) | BVorTusTovTvp | 1106020 | Tussenrekening vraagposten | B | D | altijd | ja | Bank lines that cannot be placed (ARCHITECTURE 6, Te verwerken) |

### Rubriek 3: voorraad (2, 2 on)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Standaard aan | Toelichting |
|---|---|---|---|---|---|---|---|---|---|---|
| 3000 | Voorraad bar | Bar stock | BVrdHanVoo | 3001010 | Handelsgoederen, bruto | B | D | voorraad | ja | Drinks and snacks at cost at year end |
| 3010 | Voorraad merchandise en boeken | Merchandise and book stock | BVrdHanVoo | 3001010 | Handelsgoederen, bruto | B | D | voorraad | ja | Merchandise and study books at cost |

### Rubriek 4: kosten naar aard (30, 26 on)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Standaard aan | Toelichting |
|---|---|---|---|---|---|---|---|---|---|---|
| 4000 | Zaal- en locatiehuur | Venue hire | WBedHuiBeh | 4201040 | Betaalde huur | W | D | altijd | ja | Venues for borrels, symposium, gala, lustrum; the commissie is the dimension |
| 4010 | Eten en drinken | Food and drinks at activities | WBedOrgWrc | 4207995 | Bedrijfsrestaurant en verstrekkingen consumpties werkvloer | W | D | altijd | ja | Catering and consumpties at activities, not resold through the bar |
| 4020 | Vervoer, reis en verblijf | Travel and accommodation | WBedVkkRev | 4203070 | Reis- en verblijfkosten | W | D | altijd | ja | Studiereis, excursies, bus hire, accommodation |
| 4030 | Inhuur derden | Third-party services | WBedEemWdd | 4202230 | Werk door derden, overig | W | D | altijd | ja | Speakers, artists, DJ, photographer, sound and light |
| 4040 | Materialen en decoratie | Materials and decoration | WBedEemKai | 4202040 | Kleine aanschaffingen inventaris | W | D | altijd | ja | Small purchases for activities below the capitalisation threshold |
| 4050 | Prijzen en cadeaus | Prizes and gifts | WBedVkkRel | 4203040 | Relatiegeschenken | W | D | altijd | ja | Prizes, bedankjes for speakers and volunteers |
| 4090 | Overige activiteitskosten | Other activity costs | WBedAlkOal | 4215010 | Algemene kosten | W | D | altijd | ja | What fits no other activity account |
| 4100 | Barbenodigdheden | Bar supplies | WBedEemOee | 4202280 | Overige exploitatie- en machinekosten | W | D | altijd | ja | Cups, cleaning, CO2 and other bar costs; inkoopwaarde stays in 7 |
| 4200 | Huur verenigingsruimte | Rent of the society room | WBedHuiBeh | 4201040 | Betaalde huur | W | D | altijd | ja | Kamer, sociëteit or kantoor |
| 4290 | Overige huisvestingskosten | Other housing costs | WBedHuiOhvOhv | 4201270.01 | Overige huisvestingskosten | W | D | altijd | ja | Cleaning, small repairs, energy when billed separately |
| 4300 | Drukwerk | Printing | WBedKanDru | 4206050 | Drukwerk | W | D | altijd | ja | Posters, flyers, ledenpassen |
| 4310 | Almanak en verenigingsblad | Yearbook and magazine | WBedKanDru | 4206050 | Drukwerk | W | D | altijd | ja | Often the largest print cost; own account so it stays visible |
| 4320 | ICT, website en software | IT, website and software | WBedKanSof | 4206115 | Kosten software abonnementen | W | D | altijd | ja | Congressus subscription, domain, hosting, software |
| 4330 | Promotie en ledenwerving | Promotion and recruitment | WBedVkkRea | 4203010 | Reclame- en advertentiekosten | W | D | altijd | ja | Introductieweek, merch given away, advertising |
| 4400 | Bestuurskosten | Board costs | WBedOrgOok | 4207060 | Overige organisatiekosten | W | D | altijd | ja | Board meetings, constitutieborrel, board clothing |
| 4410 | Kosten ALV | General meeting costs | WBedOrgOok | 4207060 | Overige organisatiekosten | W | D | altijd | ja | Room, drinks and printing for the ALV |
| 4420 | Kosten kascommissie | Audit committee costs | WBedOrgKvt | 4207015 | Kosten van toezicht | W | D | altijd | nee | Kascontrole (BW 2:48 lid 2); RGS 'kosten van toezicht' |
| 4430 | Representatie | Representation | WBedVkkRep | 4203060 | Representatiekosten | W | D | altijd | ja | Gifts and visits to other verenigingen, recepties |
| 4440 | KvK en leges | Chamber of Commerce and fees | WBedOrgLgv | 4207040 | Leges / vergunningen | W | D | altijd | nee | KvK registration and changes, permits (evenementenvergunning) |
| 4450 | Contributies bond en koepel | Umbrella body fees | WBedKanCea | 4206070 | Contributies en abonnementen | W | D | altijd | ja | Membership fee of a landelijke bond or koepel |
| 4500 | Verzekeringen | Insurance | WBedAssBea | 4208010 | Bedrijfsaansprakelijkheidsverzekering | W | D | altijd | ja | Aansprakelijkheid incl. bestuurdersaansprakelijkheid and evenementen |
| 4600 | Bankkosten | Bank charges | WBedAdlBan | 4210040 | Bankkosten | W | D | altijd | ja | Account fees, incasso charges |
| 4610 | Mollie-kosten | Mollie fees | WBedAdlBan | 4210040 | Bankkosten | W | D | altijd | ja | Booked gross per settlement with their btw (ARCHITECTURE 5.1) |
| 4620 | Kasverschillen | Cash differences | WBedAdlKav | 4210030 | Kasverschillen | W | D | altijd | ja | Differences on the bar and cash counts |
| 4630 | Oninbare contributie | Bad debts | WBedVkkAdd | 4203170 | Afboeking dubieuze debiteuren | W | D | altijd | ja | Written-off contributie and activity invoices |
| 4650 | Niet-aftrekbare btw | Non-deductible VAT | WBedAdlNbo | 4210100 | Niet-verrekenbare BTW op kosten | W | D | btw-plichtig | ja | Btw on costs of exempt activities; without btw status the btw stays in the cost itself |
| 4700 | Afschrijving inventaris | Depreciation equipment | WAfsAmvBei | 4102090 | Afschrijvingen Inventaris | W | D | altijd | ja | Yearly depreciation of 0100 |
| 4710 | Dotatie voorziening groot onderhoud | Addition to maintenance provision | WBedHuiDvg | 4201230 | Dotatie voorziening groot onderhoud gebouwen | W | D | altijd | nee | Yearly addition to 0600; the RGS code names buildings, the closest dotatie code |
| 4800 | Vrijwilligersvergoedingen | Volunteer allowances | WBedOvpOvb | 4012077 | (Overige) Vergoedingen personeel | W | D | altijd | nee | Vrijwilligersvergoedingen (Wet LB 1964 art. 2 lid 6 and 7); RGS has no volunteer code (#92) |
| 4900 | Algemene kosten | General expenses | WBedAlkOal | 4215010 | Algemene kosten | W | D | altijd | ja | Office supplies and what fits nowhere else |

### Rubriek 7: inkoopwaarde (4, 3 on)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Standaard aan | Toelichting |
|---|---|---|---|---|---|---|---|---|---|---|
| 7000 | Inkoop bar | Cost of bar sales | WKprInhInh | 7005010 | Inkoopwaarde handelsgoederen | W | D | altijd | ja | Drinks and snacks bought for resale |
| 7010 | Inkoop merchandise | Cost of merchandise sold | WKprInhInh | 7005010 | Inkoopwaarde handelsgoederen | W | D | altijd | ja | Merchandise bought for resale |
| 7020 | Inkoop boeken | Cost of books sold | WKprInhInh | 7005010 | Inkoopwaarde handelsgoederen | W | D | boekverkoop | nee | Study books bought for resale to leden |
| 7090 | Voorraadverschillen | Stock differences | WKprInhVrv | 7005020 | Voorraadverschillen handelsgoederen | W | D | voorraad | ja | Difference between counted and booked stock |

### Rubriek 8: opbrengsten (13, 12 on)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Standaard aan | Toelichting |
|---|---|---|---|---|---|---|---|---|---|---|
| 8000 | Contributie | Membership fees | WOvbSgbBvlBvl | 8214210 | Bijdragen van leden | W | C | altijd | ja | Yearly contributie; RGS 'bijdragen van leden' (selection OZW) |
| 8020 | Donaties | Donations | WOvbSgbBvdBvd | 8214110 | Bijdragen van donateurs | W | C | altijd | ja | Donateurs, oud-leden, reünisten |
| 8100 | Deelnemersbijdragen activiteiten | Participant fees | WOvbLpdLpdDnb | 8215010.01 | Deelnemersbijdragen | W | C | altijd | ja | Tickets and fees for activities, studiereis, gala, symposium; commissie as dimension |
| 8200 | Sponsoring en partners | Sponsorship and partners | WOvbSpdSpd | 8216010 | Sponsorbijdragen | W | C | altijd | ja | Sponsor and partner contracts; with a tegenprestatie this is a btw-belaste dienst |
| 8210 | Bedrijfsevenementen | Company events | WOmzNodOdh | 8003010 | 1a. Netto-omzet uit verleende diensten belast met hoog tarief | W | C | altijd | ja | Lunchlezingen, inhousedagen, carrièrebeurs fees paid by companies |
| 8300 | Subsidie universiteit | University subsidy | WOvbOrsOsuSoo | 8207050.03 | Subsidiebaten van overige overheden | W | C | altijd | ja | Institutional subsidy from university or faculty |
| 8310 | Subsidie gemeente | Municipal subsidy | WOvbOrsOsuSov | 8207050.02 | Subsidiebaten van overheden | W | C | altijd | ja | Municipal grants |
| 8320 | Bijdragen fondsen | Grants from foundations | WOvbOrsOsuSpo | 8207050.06 | Subsidiebaten van private organisaties | W | C | altijd | ja | Fondsen and other private organisations |
| 8400 | Omzet bar hoog tarief | Bar sales standard rate | WOmzNohOlh | 8002010 | 1a. Netto-omzet uit verkoop van handelsgoederen belast met hoog tarief | W | C | altijd | ja | Alcoholic drinks (21%) |
| 8410 | Omzet bar laag tarief | Bar sales reduced rate | WOmzNohOlv | 8002020 | 1b. Netto-omzet uit verkoop van handelsgoederen belast met laag tarief | W | C | altijd | ja | Soft drinks and food (9%) |
| 8420 | Omzet merchandise | Merchandise sales | WOmzNohOlh | 8002010 | 1a. Netto-omzet uit verkoop van handelsgoederen belast met hoog tarief | W | C | altijd | ja | Merchandise (21%) |
| 8430 | Omzet boeken | Book sales | WOmzNohOlv | 8002020 | 1b. Netto-omzet uit verkoop van handelsgoederen belast met laag tarief | W | C | boekverkoop | nee | Study books (9%) |
| 8900 | Overige opbrengsten | Other income | WOvbOvoOvo | 8213010 | Overige opbrengsten niet elders genoemd | W | C | altijd | ja | Lotteries at a gala (fiscal-scope), small incidental income |

### Rubriek 9: financiële posten en vpb (3, 2 on)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Standaard aan | Toelichting |
|---|---|---|---|---|---|---|---|---|---|---|
| 9000 | Rente bank en spaarrekening | Interest on bank and savings | WFbeRlmRlm | 8402110 | Rente liquide middelen | W | C | altijd | ja | Interest on bank and savings accounts; negative interest reports on the omslagcode WFbeOrlRkb (8406050, Rente en kosten bank) |
| 9010 | Rente depositorekening | Interest on deposit | WFbeRlmOdr | 8402010 | Rentebaten depositorekeningen | W | C | altijd | nee | Interest on 1120 |
| 9200 | Vennootschapsbelasting | Corporate income tax | WBelBgrBgr | 9101010 | Belastingen uit huidig boekjaar | W | D | vpb-plichtig | ja | Vpb over the onderneming part (Wet Vpb 1969 art. 2 lid 8) |

## Decisions (owner, 2026-12-15)

1. **Mollie-saldo** on `BVorTusTon` under the vorderingen, never the kruisposten under liquide middelen (see above).
2. **Contributie** on `WOvbSgbBvlBvl` Bijdragen van leden (OZW), not `WOvbBueCtb` Contributies, which sits under fondsenwerving.
3. **Bar revenue in two accounts by tariff** (8400 hoog, 8410 laag), because the `WOmz` codes carry a tariff in their name; the btw rubriek still comes from the btw code on each line.
4. **No bijzondere baten en lasten accounts.** RGS 3.9 has no extraordinary-items code, so such accounts would land in the operating result anyway.
5. **Eten en drinken at activities** on `WBedOrgWrc` (Bedrijfsrestaurant en verstrekkingen consumpties werkvloer); RGS has no categorial code for event catering.
6. **Not in the list,** each one an RGS account the penningmeester can enable: Voorziening oninbare vorderingen and its dotatie, Terug te betalen subsidies, Btw-afdracht, Tussenrekening beginbalans, Inschrijfgeld, Kaartverkoop (`WOvbLpdLpdRec` Recettes), Website apart (`WBedVkkWeb`), Notariskosten, Giften, a second insurance account. There is no separate barkas: of the 11 jaarverslagen none had one, so bar cash stays on 1000 Kas.
7. **Contributies bond en koepel** (4450, on) on `WBedKanCea` Contributies en abonnementen: 4 of the 11 jaarverslagen pay a koepel.
8. **Interest** on 9000 Rente bank en spaarrekening, `WFbeRlmRlm` Rente liquide middelen (8402110, C), on: 6 of the 11 jaarverslagen show interest. Negative interest reports on its omslagcode `WFbeOrlRkb` Rente en kosten bank (8406050). The deposito pair 1120 Depositorekening (`BLimBanDep`) and 9010 Rente depositorekening (`WFbeRlmOdr`) is off: 1 of 11 had a deposito.
9. **Off by default:** 1250 Waarborgsommen, 1260 Rekening-courant bestuursleden, 4420 Kosten kascommissie and 4440 KvK en leges. The book accounts 7020 and 8430 turn on when the vereniging enables boekverkoop.
10. **Reserves.** A reservation the bestuur or the ALV decides is a bestemmingsreserve, part of equity (BW 2:373 lid 1), shown as resultaatbestemming below the result in the begroting and the jaarcijfers, never a cost line; a real commitment to a third party is a liability. On: 0510 Bestemmingsreserve lustrum and 0520 Bestemmingsreserve overig, both `BEivBerBer` (10 of 11 jaarverslagen keep such potjes). A buffer floor (months of costs or an amount) is a setting on 0500 Algemene reserve with a warning, because most verenigingen keep their buffer there. Off: 0530 Continuïteitsreserve (`BEivOvrCor`) and 0540 Bestemmingsfonds (`BEivBefBef`). The university subsidy accounts 8300, 1220 and 1430 stay on.
11. **Voorziening groot onderhoud** (0600 `BVrzOvzVvg`, dotatie 4710), off: BW 2:374 lid 1 second sentence allows a voorziening for costs spread over years. A lustrum is never a voorziening: it is a choice of the vereniging, so it is a bestemmingsreserve. RGS has a dotatie code per asset kind and none generic; 4710 uses `WBedHuiDvg` (gebouwen), and the penningmeester picks the inventaris code `WBedEemDvi` when the maintenance is of inventaris.
12. **Vrijwilligersvergoedingen** (4800, off) on `WBedOvpOvb` (Overige) Vergoedingen personeel: RGS has no code for volunteers (upstream report #92).
13. **Foreign currency** is booked in euro with the rate and its source (`.claude/rules/reliability.md`); no account per currency.

Titel 9 of BW Boek 2 binds a vereniging only when BW 2:360 lid 3 applies (an onderneming above the thresholds); every other vereniging reports under BW 2:48 lid 1 and BW 2:10, and OpenCash follows 2:373 and 2:374 for them by analogy.

## Choices made on the sources

The penningmeester can change each of these per vereniging; the default follows the RGS tree.

1. Balans accounts map at level 4 and a posting line carries the level-5 mutatie code, which the verloopoverzicht of eigen vermogen and vaste activa needs.
2. Algemene reserve on `BEivOvrAlr`, not `BEivSevVnk` Verenigingskapitaal, which has no selection flag.
3. Te betalen declaraties on `BSchOvsLed` Ledenrekeningen overige schulden; `BSchCreKcr` Kostencrediteuren fits when non-members also submit.
4. Debiteuren leden on `BVorOvrLek` Ledenrekeningen, apart from 1200 Debiteuren on `BVorDebHad`.
5. 8210 Bedrijfsevenementen on `WOmzNodOdh` (diensten hoog tarief); the tariff in the name does not set the btw, the btw code on the line does.
6. Subsidie universiteit on `WOvbOrsOsuSoo` (van overige overheden) and gemeente on `WOvbOrsOsuSov` (van overheden); RGS does not define the split further.
7. Kascommissie costs (4420, off) on `WBedOrgKvt` Kosten van toezicht.
8. 1260 Rekening-courant bestuursleden (off) is one account on the debit code `BVorOvrRcb`; the balance report shows a credit balance under `BSchOvsRcb`, the same way an omslagcode works.

## Verification

`scripts/rgs/check-default-chart.py` reads `Totaal-RGS3.9-def` and `MKB-RGS3.9-def` from the workbook and checks each row of the CSV:

- the RGS code exists and is not marked `Inactief` (a cell holding only whitespace, as for `WBedHuiDkg`, counts as active);
- the referentienummer matches (the workbook stores some as numbers, so both sides are zero-padded to seven digits before comparing);
- the omschrijving equals the workbook's "Omschrijving (verkort)";
- D/C equals the workbook's D/C, and B/W equals the first letter of the code;
- the level is 4 or 5; a W code has no children; a balans code may have level-5 children (reported);
- the number has 4 digits, is unique, and its first digit fits the side (0 to 3 balans, 4 to 9 W&V);
- Voorwaarde is one of `altijd`, `btw-plichtig`, `vpb-plichtig`, `voorraad`, `boekverkoop`, and Standaard aan is `ja` or `nee`;
- the accounts on by default number between 50 and 80.

It prints the selection flags and MKB membership per row. A negative run with `BLimKru` (level 3), `WBedHuiGwe` (W code with children) and a wrong referentienummer and D/C failed all three as expected; a row on `WBedHuiDkg` passes, and a row with an unknown Voorwaarde and Standaard aan fails.

Run: `python3 -I scripts/rgs/check-default-chart.py <path>/Definitieve_versie_RGS_3.9.xlsx docs/research/default-chart-of-accounts.csv` (needs openpyxl). Output on the list:

```text
PASS 0100 BMvaBeiVvp      on; 8 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 0110 BMvaBeiCae      on; 6 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 0500 BEivOvrAlr      on; 26 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,Zorg,BV,OZW
PASS 0510 BEivBerBer      on; 4 level-5 child codes (mutaties or detail); level 4; not in MKB sheet; flags: Uitgebr,Zorg,OZW-Coop-Sticht-FWO,Stichting,OZW,FWO
PASS 0520 BEivBerBer      on; 4 level-5 child codes (mutaties or detail); level 4; not in MKB sheet; flags: Uitgebr,Zorg,OZW-Coop-Sticht-FWO,Stichting,OZW,FWO
PASS 0530 BEivOvrCor      off; 13 level-5 child codes (mutaties or detail); level 4; not in MKB sheet; flags: Uitgebr,OZW-Coop-Sticht-FWO,FWO
PASS 0540 BEivBefBef      off; 4 level-5 child codes (mutaties or detail); level 4; not in MKB sheet; flags: Uitgebr,Zorg,OZW-Coop-Sticht-FWO,Stichting,OZW,FWO
PASS 0590 BEivOreRvh      on; 16 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,Zorg,BV,OZW
PASS 0600 BVrzOvzVvg      off; 6 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,Zorg
PASS 1000 BLimKasKas      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg,Afrek syst
PASS 1100 BLimBanRba      on; 10 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg,Afrek syst
PASS 1110 BLimBanSpa      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1120 BLimBanDep      off; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1200 BVorDebHad      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Afrek syst,Uitbr5
PASS 1210 BVorOvrLek      on; level 4; in MKB sheet; flags: Basis,Uitgebr,WoCo,Zorg
PASS 1220 BVorTskTvs      on; level 4; in MKB sheet; flags: Uitgebr,WoCo,Zorg
PASS 1230 BVorOvaOoa      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 1240 BVorOvaVan      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1250 BVorOvrWbs      off; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1260 BVorOvrRcb      off; 5 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,WoCo,Zorg,BV
PASS 1400 BSchCreHac      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg,Afrek syst
PASS 1410 BSchOvsLed      on; level 4; not in MKB sheet; flags: WoCo,WoCo
PASS 1420 BSchOpaNbi      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1425 BSchOpaNbi      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1430 BSchOpaVsu      on; level 4; not in MKB sheet; flags: Zorg,Zorg
PASS 1440 BSchOpaNtb      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1450 BSchOvsWaa      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1600 BSchBepBtw      on; 16 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 1610 BSchBepBoo      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 1650 BSchBepVpb      on; 8 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,WoCo,Zorg,BV
PASS 2000 BLimKruSto      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg,Afrek syst
PASS 2010 BVorTusTon      on; 2 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 2020 BLimKruPib      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg,Afrek syst
PASS 2100 BVorTusTovTvp   on; level 5; in MKB sheet; flags: Uitgebr,WoCo,Nivo5,Uitbr5
PASS 3000 BVrdHanVoo      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,Zorg,Afrek syst
PASS 3010 BVrdHanVoo      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,Zorg,Afrek syst
PASS 4000 WBedHuiBeh      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4010 WBedOrgWrc      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4020 WBedVkkRev      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4030 WBedEemWdd      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4040 WBedEemKai      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4050 WBedVkkRel      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4090 WBedAlkOal      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4100 WBedEemOee      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4200 WBedHuiBeh      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4290 WBedHuiOhvOhv   on; level 5; not in MKB sheet; flags: WoCo,WoCo,Nivo5
PASS 4300 WBedKanDru      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4310 WBedKanDru      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4320 WBedKanSof      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4330 WBedVkkRea      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4400 WBedOrgOok      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg
PASS 4410 WBedOrgOok      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg
PASS 4420 WBedOrgKvt      off; level 4; in MKB sheet; flags: Basis,Uitgebr,WoCo,Zorg
PASS 4430 WBedVkkRep      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4440 WBedOrgLgv      off; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,Zorg
PASS 4450 WBedKanCea      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4500 WBedAssBea      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4600 WBedAdlBan      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4610 WBedAdlBan      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4620 WBedAdlKav      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4630 WBedVkkAdd      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4650 WBedAdlNbo      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4700 WAfsAmvBei      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4710 WBedHuiDvg      off; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,Zorg
PASS 4800 WBedOvpOvb      off; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4900 WBedAlkOal      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 7000 WKprInhInh      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Afrek syst
PASS 7010 WKprInhInh      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Afrek syst
PASS 7020 WKprInhInh      off; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Afrek syst
PASS 7090 WKprInhVrv      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,Afrek syst
PASS 8000 WOvbSgbBvlBvl   on; level 5; not in MKB sheet; flags: Uitgebr,OZW-Coop-Sticht-FWO,Nivo5,OZW
PASS 8020 WOvbSgbBvdBvd   on; level 5; not in MKB sheet; flags: Uitgebr,OZW-Coop-Sticht-FWO,Nivo5,OZW
PASS 8100 WOvbLpdLpdDnb   on; level 5; not in MKB sheet; flags: OZW-Coop-Sticht-FWO,Nivo5,OZW,FWO
PASS 8200 WOvbSpdSpd      on; level 4; not in MKB sheet; flags: OZW-Coop-Sticht-FWO,OZW
PASS 8210 WOmzNodOdh      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg
PASS 8300 WOvbOrsOsuSoo   on; level 5; not in MKB sheet; flags: OZW-Coop-Sticht-FWO,Nivo5
PASS 8310 WOvbOrsOsuSov   on; level 5; not in MKB sheet; flags: OZW-Coop-Sticht-FWO,Nivo5
PASS 8320 WOvbOrsOsuSpo   on; level 5; not in MKB sheet; flags: OZW-Coop-Sticht-FWO,Nivo5
PASS 8400 WOmzNohOlh      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg,Afrek syst
PASS 8410 WOmzNohOlv      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg,Afrek syst
PASS 8420 WOmzNohOlh      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg,Afrek syst
PASS 8430 WOmzNohOlv      off; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg,Afrek syst
PASS 8900 WOvbOvoOvo      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 9000 WFbeRlmRlm      on; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 9010 WFbeRlmOdr      off; level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 9200 WBelBgrBgr      on; level 4; in MKB sheet; flags: Basis,Uitgebr,WoCo,Zorg,BV

accounts per rubriek: 0: 9, 1: 21, 2: 4, 3: 2, 4: 30, 7: 4, 8: 13, 9: 3
rows 86; on by default 73 (target 50 to 80): PASS
on by default for a vereniging without btw, vpb or stock: 65
selection columns in the workbook: Basis, Uitgebr, EZ/VOF, ZZP, WoCo, Zorg, Inactief, BB, Agro, WKR, EZ/VOF, BV, WoCo, Zorg, Bank, OZW-Coop-Sticht-FWO, Afrek syst, Nivo5, Uitbr5, Stichting, OZW, FWO, Coop
vereniging selection column: none
result: 86 pass, 0 fail
```
