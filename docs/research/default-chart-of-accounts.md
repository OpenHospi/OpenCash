<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Default chart of accounts (standaard rekeningschema)

The curated default that issue #33 asks for: the 76 accounts a new studie- or studentenvereniging starts with. The owner agreed to the list on 2026-12-15 (docs/ARCHITECTURE.md 4.8). `docs/research/default-chart-of-accounts.csv` holds the same rows as data.

## Sources and method

- **RGS version:** Referentie Grootboekschema 3.9, "Definitieve versie RGS 3.9 op basis van NT21-FT21", sheet `Totaal-RGS3.9-def` of the cached workbook `.vendor-cache/sbr-nt/Definitieve_versie_RGS_3.9.xlsx`. Every code, referentienummer, omschrijving (the "Omschrijving (verkort)" column) and D/C in the tables is checked against that sheet by `scripts/rgs/check-default-chart.py`. The workbook is cache only; issue #30 adds its fetch script.
- **Owner rules applied:** 4-digit numbers, first digit is the rubriek (0 vaste activa and eigen vermogen; 1 kas, bank, vorderingen, schulden; 2 tussenrekeningen; 3 voorraad; 4 all costs by nature; 7 only inkoopwaarde; 8 opbrengsten; 9 financial items and vpb), groups per hundred, accounts per ten. Commissies are a dimension on the line, never an account, so gala, lustrum, studiereis, symposium and borrels have no account of their own: their costs sit in 4 by nature and their income in 8100 with the commissie as dimension.
- **Bookable level:** RGS has five levels (1 balans/W&V, 2 hoofdrubriek, 3 rubriek, 4 rekening, 5 mutatie or detail). The list books only on level 4 or 5. A W&V code is always a leaf. A balans code sits at level 4, the rekening; its level-5 children are mutatie codes (beginbalans, investeringen, afschrijvingen, toevoegingen, resultaatbestemming) that a posting line can carry for the verloopoverzicht. The workbook's own Recap sheet describes mapping at level 4 by dropping level 5 ("Ik wil gaan afkoppelen op niveau 4").
- **Categorial layout:** the baten en lasten follow the categoriale indeling (`WBed`, ARCHITECTURE 4.8). The functional codes (`WVkf`, `WAkf`) are not used, even where one reads well (`WVkfVkfEve` "Kosten evenementen en bijeenkomsten"), because mixing them breaks the categorial totals.
- **Same RGS code on more accounts:** allowed by RGS (own numbering and descriptions, the reference code is the link). The list does it where the vereniging wants a separate line the RGS tree does not split (4300 Drukwerk and 4310 Almanak; 4600 Bankkosten and 4610 Mollie-kosten; 7000 to 7020 inkoop).
- **Visibility:** the column Voorwaarde says when an account shows: `altijd`, `btw-plichtig` (btw status from 4.7), `vpb-plichtig`, `voorraad` (the vereniging keeps stock). 76 accounts in total, 68 shown to a vereniging without btw, vpb or stock.

### Selections in RGS 3.9: none for verenigingen

The workbook's selection columns are `Basis`, `Uitgebr`, `EZ/VOF`, `ZZP`, `WoCo`, `Zorg`, then the filters `Inactief`, `BB`, `Agro`, `WKR`, `EZ/VOF`, `BV`, `WoCo`, `Zorg`, `Bank`, `OZW-Coop-Sticht-FWO`, `Afrek syst`, `Nivo5`, `Uitbr5`, `Stichting`, `OZW`, `FWO`, `Coop`. There is no vereniging selection; the record in ARCHITECTURE 4.8 is right. The closest is `OZW` (onderneming zonder winstoogmerk, 51 codes per the Recap sheet), which carries the codes a vereniging needs that MKB lacks: `BEivBerBer` Bestemmingsreserve, `WOvbSgbBvl` Bijdragen van leden, `WOvbLpdLpdDnb` Deelnemersbijdragen, `WOvbSpdSpd` Sponsorbijdragen. The word "vereniging" occurs in seven omschrijvingen, of which only `BEivSevVnk` Verenigingskapitaal (0509060) is about the entity itself; it has no selection flag at all.

Eleven codes in the list are absent from the `MKB-RGS3.9-def` sheet (the RGS MKB subset), among them contributie, donaties, deelnemersbijdragen, sponsoring, the subsidies and the bestemmingsreserve. OpenCash must therefore load the full `Totaal` sheet, not the MKB subset.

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

### Rubriek 0: vaste activa en eigen vermogen (5)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Toelichting |
|---|---|---|---|---|---|---|---|---|---|
| 0100 | Inventaris | Furniture and equipment (cost) | BMvaBeiVvp | 0215010 | Verkrijgings- of vervaardigingsprijs | B | D | altijd | Bar, kamer and stage equipment above the capitalisation threshold; BW 2:366 materiële vaste activa |
| 0110 | Afschrijving inventaris | Accumulated depreciation equipment | BMvaBeiCae | 0215020 | Cumulatieve afschrijvingen en waardeverminderingen | B | C | altijd | Contra account of 0100; yearly charge on 4700 |
| 0500 | Algemene reserve | General reserve | BEivOvrAlr | 0506001 | Algemene reserve | B | C | altijd | Free equity of the vereniging; result is allocated here (mutatie BEivOvrAlrAvh) |
| 0510 | Bestemmingsreserve lustrum | Earmarked reserve lustrum | BEivBerBer | 0505020 | Bestemmingsreserve | B | C | altijd | Board-earmarked part of equity; additions via resultaatbestemming (BEivBerBerAvh), never a cost |
| 0590 | Resultaat boekjaar | Result for the year | BEivOreRvh | 0506020 | Resultaat van het boekjaar | B | C | altijd | Holds the closed year's result until the ALV approves the resultaatbestemming |

### Rubriek 1: kas, bank, vorderingen en schulden (19)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Toelichting |
|---|---|---|---|---|---|---|---|---|---|
| 1000 | Kas | Cash | BLimKasKas | 1001010 | Kas | B | D | altijd | Cash box, incl. bar cash |
| 1100 | Bank | Bank current account | BLimBanRba | 1002010 | Rekening-courant bank | B | D | altijd | Every bank account is the vereniging's (ARCHITECTURE 4.5); one account per IBAN |
| 1110 | Spaarrekening | Savings account | BLimBanSpa | 1002070 | (Bedrijfs)spaarrekening | B | D | altijd | Savings, often where the lustrum reserve is kept |
| 1200 | Debiteuren | Trade receivables | BVorDebHad | 1101010 | Handelsdebiteuren nominaal | B | D | altijd | Sponsors, partners and other non-members |
| 1210 | Debiteuren leden | Member receivables | BVorOvrLek | 1103180 | Ledenrekeningen | B | D | altijd | Open contributie and activity invoices of leden (Congressus invoices) |
| 1220 | Nog te ontvangen subsidies | Subsidies receivable | BVorTskTvs | 1103060 | Te vorderen overige subsidies | B | D | altijd | Granted subsidy not yet paid at year end |
| 1230 | Nog te ontvangen bedragen | Accrued income | BVorOvaOoa | 1104060 | Overige overlopende activa | B | D | altijd | Other income earned but not yet received |
| 1240 | Vooruitbetaalde kosten | Prepaid expenses | BVorOvaVan | 1104240 | Vooruitbetaalde andere kosten | B | D | altijd | Deposits on next year's venues, travel and gala |
| 1250 | Waarborgsommen | Deposits paid | BVorOvrWbs | 1103010 | Waarborgsommen | B | D | altijd | Borg paid to a landlord or venue |
| 1260 | Rekening-courant bestuursleden | Current account board members | BVorOvrRcb | 1103140 | Rekening-courant bestuurders | B | D | altijd | Advances to and from board members; RGS has a separate credit code BSchOvsRcb |
| 1400 | Crediteuren | Trade payables | BSchCreHac | 1203010 | Handelscrediteuren nominaal | B | C | altijd | Supplier invoices |
| 1410 | Te betalen declaraties | Expense claims payable | BSchOvsLed | 1209145 | Ledenrekeningen | B | C | altijd | Approved declaraties of leden awaiting payment (ARCHITECTURE 4.5) |
| 1420 | Vooruitontvangen contributie | Contributions received in advance | BSchOpaNbi | 1210100 | Nog te betalen  / vooruitontvangen bijdragen | B | C | altijd | Contributie for a later boekjaar; matches the September to August year (4.9) |
| 1430 | Vooruitontvangen subsidies | Subsidies received in advance | BSchOpaVsu | 1210300 | Vooruitontvangen subsidies | B | C | altijd | Subsidy received for a later period or not yet spent |
| 1440 | Nog te betalen kosten | Accrued expenses | BSchOpaNtb | 1210020 | Nog te betalen andere kosten | B | C | altijd | Costs of this year invoiced next year |
| 1450 | Ontvangen borg | Deposits received | BSchOvsWaa | 1209135 | Waarborgsommen | B | C | altijd | Borg received from leden or renters (keys, materiaal) |
| 1600 | Te betalen btw | VAT payable | BSchBepBtw | 1205010 | Te betalen Omzetbelasting | B | C | btw-plichtig | Output VAT; the aangifte rubriek comes from the btw code per line (4.8) |
| 1610 | Te vorderen btw | Input VAT | BSchBepBoo | 1205027 | 5b Voorbelasting | B | D | btw-plichtig | Voorbelasting, rubriek 5b; Wet OB 1968 art. 15 |
| 1650 | Te betalen vennootschapsbelasting | Corporate income tax payable | BSchBepVpb | 1207010 | Te betalen vennootschapsbelasting | B | C | vpb-plichtig | Only when the vereniging drives an onderneming (Wet Vpb 1969 art. 2 lid 8) |

### Rubriek 2: tussenrekeningen (4)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Toelichting |
|---|---|---|---|---|---|---|---|---|---|
| 2000 | Kruisposten | Money in transit | BLimKruSto | 1003010 | Stortingen onderweg | B | D | altijd | Transfers between own accounts and cash deposits on the way |
| 2010 | Mollie-saldo | Mollie balance | BVorTusTon | 1105900 | Tussenrekeningen ontvangsten | B | D | altijd | Claim on Mollie until the payout reaches the bank (ARCHITECTURE 5.1); omslagcode BSchTusTon when negative |
| 2020 | Pinbetalingen onderweg | Card payments in transit | BLimKruPib | 1003020 | PIN betalingen | B | D | altijd | Bar pin terminal settlements (SumUp, Zettle and the like) |
| 2100 | Nog te verwerken | Suspense (unresolved items) | BVorTusTovTvp | 1106020 | Tussenrekening vraagposten | B | D | altijd | Bank lines that cannot be placed (ARCHITECTURE 6, Te verwerken) |

### Rubriek 3: voorraad (2)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Toelichting |
|---|---|---|---|---|---|---|---|---|---|
| 3000 | Voorraad bar | Bar stock | BVrdHanVoo | 3001010 | Handelsgoederen, bruto | B | D | voorraad | Drinks and snacks at cost at year end |
| 3010 | Voorraad merchandise en boeken | Merchandise and book stock | BVrdHanVoo | 3001010 | Handelsgoederen, bruto | B | D | voorraad | Merchandise and study books at cost |

### Rubriek 4: kosten naar aard (27)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Toelichting |
|---|---|---|---|---|---|---|---|---|---|
| 4000 | Zaal- en locatiehuur | Venue hire | WBedHuiBeh | 4201040 | Betaalde huur | W | D | altijd | Venues for borrels, symposium, gala, lustrum; the commissie is the dimension |
| 4010 | Eten en drinken | Food and drinks at activities | WBedOrgWrc | 4207995 | Bedrijfsrestaurant en verstrekkingen consumpties werkvloer | W | D | altijd | Catering and consumpties at activities, not resold through the bar |
| 4020 | Vervoer, reis en verblijf | Travel and accommodation | WBedVkkRev | 4203070 | Reis- en verblijfkosten | W | D | altijd | Studiereis, excursies, bus hire, accommodation |
| 4030 | Inhuur derden | Third-party services | WBedEemWdd | 4202230 | Werk door derden, overig | W | D | altijd | Speakers, artists, DJ, photographer, sound and light |
| 4040 | Materialen en decoratie | Materials and decoration | WBedEemKai | 4202040 | Kleine aanschaffingen inventaris | W | D | altijd | Small purchases for activities below the capitalisation threshold |
| 4050 | Prijzen en cadeaus | Prizes and gifts | WBedVkkRel | 4203040 | Relatiegeschenken | W | D | altijd | Prizes, bedankjes for speakers and volunteers |
| 4090 | Overige activiteitskosten | Other activity costs | WBedAlkOal | 4215010 | Algemene kosten | W | D | altijd | What fits no other activity account |
| 4100 | Barbenodigdheden | Bar supplies | WBedEemOee | 4202280 | Overige exploitatie- en machinekosten | W | D | altijd | Cups, cleaning, CO2 and other bar costs; inkoopwaarde stays in 7 |
| 4200 | Huur verenigingsruimte | Rent of the society room | WBedHuiBeh | 4201040 | Betaalde huur | W | D | altijd | Kamer, sociëteit or kantoor |
| 4290 | Overige huisvestingskosten | Other housing costs | WBedHuiOhvOhv | 4201270.01 | Overige huisvestingskosten | W | D | altijd | Cleaning, small repairs, energy when billed separately |
| 4300 | Drukwerk | Printing | WBedKanDru | 4206050 | Drukwerk | W | D | altijd | Posters, flyers, ledenpassen |
| 4310 | Almanak en verenigingsblad | Yearbook and magazine | WBedKanDru | 4206050 | Drukwerk | W | D | altijd | Often the largest print cost; own account so it stays visible |
| 4320 | ICT, website en software | IT, website and software | WBedKanSof | 4206115 | Kosten software abonnementen | W | D | altijd | Congressus subscription, domain, hosting, software |
| 4330 | Promotie en ledenwerving | Promotion and recruitment | WBedVkkRea | 4203010 | Reclame- en advertentiekosten | W | D | altijd | Introductieweek, merch given away, advertising |
| 4400 | Bestuurskosten | Board costs | WBedOrgOok | 4207060 | Overige organisatiekosten | W | D | altijd | Board meetings, constitutieborrel, board clothing |
| 4410 | Kosten ALV | General meeting costs | WBedOrgOok | 4207060 | Overige organisatiekosten | W | D | altijd | Room, drinks and printing for the ALV |
| 4420 | Kosten kascommissie | Audit committee costs | WBedOrgKvt | 4207015 | Kosten van toezicht | W | D | altijd | Kascontrole (BW 2:48 lid 2); RGS 'kosten van toezicht' |
| 4430 | Representatie | Representation | WBedVkkRep | 4203060 | Representatiekosten | W | D | altijd | Gifts and visits to other verenigingen, recepties |
| 4440 | KvK en leges | Chamber of Commerce and fees | WBedOrgLgv | 4207040 | Leges / vergunningen | W | D | altijd | KvK registration and changes, permits (evenementenvergunning) |
| 4500 | Verzekeringen | Insurance | WBedAssBea | 4208010 | Bedrijfsaansprakelijkheidsverzekering | W | D | altijd | Aansprakelijkheid incl. bestuurdersaansprakelijkheid and evenementen |
| 4600 | Bankkosten | Bank charges | WBedAdlBan | 4210040 | Bankkosten | W | D | altijd | Account fees, incasso charges |
| 4610 | Mollie-kosten | Mollie fees | WBedAdlBan | 4210040 | Bankkosten | W | D | altijd | Booked gross per settlement with their btw (ARCHITECTURE 5.1) |
| 4620 | Kasverschillen | Cash differences | WBedAdlKav | 4210030 | Kasverschillen | W | D | altijd | Differences on the bar and cash counts |
| 4630 | Oninbare contributie | Bad debts | WBedVkkAdd | 4203170 | Afboeking dubieuze debiteuren | W | D | altijd | Written-off contributie and activity invoices |
| 4650 | Niet-aftrekbare btw | Non-deductible VAT | WBedAdlNbo | 4210100 | Niet-verrekenbare BTW op kosten | W | D | btw-plichtig | Btw on costs of exempt activities; without btw status the btw stays in the cost itself |
| 4700 | Afschrijving inventaris | Depreciation equipment | WAfsAmvBei | 4102090 | Afschrijvingen Inventaris | W | D | altijd | Yearly depreciation of 0100 |
| 4900 | Algemene kosten | General expenses | WBedAlkOal | 4215010 | Algemene kosten | W | D | altijd | Office supplies and what fits nowhere else |

### Rubriek 7: inkoopwaarde (4)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Toelichting |
|---|---|---|---|---|---|---|---|---|---|
| 7000 | Inkoop bar | Cost of bar sales | WKprInhInh | 7005010 | Inkoopwaarde handelsgoederen | W | D | altijd | Drinks and snacks bought for resale |
| 7010 | Inkoop merchandise | Cost of merchandise sold | WKprInhInh | 7005010 | Inkoopwaarde handelsgoederen | W | D | altijd | Merchandise bought for resale |
| 7020 | Inkoop boeken | Cost of books sold | WKprInhInh | 7005010 | Inkoopwaarde handelsgoederen | W | D | altijd | Study books bought for resale to leden |
| 7090 | Voorraadverschillen | Stock differences | WKprInhVrv | 7005020 | Voorraadverschillen handelsgoederen | W | D | voorraad | Difference between counted and booked stock |

### Rubriek 8: opbrengsten (13)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Toelichting |
|---|---|---|---|---|---|---|---|---|---|
| 8000 | Contributie | Membership fees | WOvbSgbBvlBvl | 8214210 | Bijdragen van leden | W | C | altijd | Yearly contributie; RGS 'bijdragen van leden' (selection OZW) |
| 8020 | Donaties | Donations | WOvbSgbBvdBvd | 8214110 | Bijdragen van donateurs | W | C | altijd | Donateurs, oud-leden, reünisten |
| 8100 | Deelnemersbijdragen activiteiten | Participant fees | WOvbLpdLpdDnb | 8215010.01 | Deelnemersbijdragen | W | C | altijd | Tickets and fees for activities, studiereis, gala, symposium; commissie as dimension |
| 8200 | Sponsoring en partners | Sponsorship and partners | WOvbSpdSpd | 8216010 | Sponsorbijdragen | W | C | altijd | Sponsor and partner contracts; with a tegenprestatie this is a btw-belaste dienst |
| 8210 | Bedrijfsevenementen | Company events | WOmzNodOdh | 8003010 | 1a. Netto-omzet uit verleende diensten belast met hoog tarief | W | C | altijd | Lunchlezingen, inhousedagen, carrièrebeurs fees paid by companies |
| 8300 | Subsidie universiteit | University subsidy | WOvbOrsOsuSoo | 8207050.03 | Subsidiebaten van overige overheden | W | C | altijd | Institutional subsidy from university or faculty |
| 8310 | Subsidie gemeente | Municipal subsidy | WOvbOrsOsuSov | 8207050.02 | Subsidiebaten van overheden | W | C | altijd | Municipal grants |
| 8320 | Bijdragen fondsen | Grants from foundations | WOvbOrsOsuSpo | 8207050.06 | Subsidiebaten van private organisaties | W | C | altijd | Fondsen and other private organisations |
| 8400 | Omzet bar hoog tarief | Bar sales standard rate | WOmzNohOlh | 8002010 | 1a. Netto-omzet uit verkoop van handelsgoederen belast met hoog tarief | W | C | altijd | Alcoholic drinks (21%) |
| 8410 | Omzet bar laag tarief | Bar sales reduced rate | WOmzNohOlv | 8002020 | 1b. Netto-omzet uit verkoop van handelsgoederen belast met laag tarief | W | C | altijd | Soft drinks and food (9%) |
| 8420 | Omzet merchandise | Merchandise sales | WOmzNohOlh | 8002010 | 1a. Netto-omzet uit verkoop van handelsgoederen belast met hoog tarief | W | C | altijd | Merchandise (21%) |
| 8430 | Omzet boeken | Book sales | WOmzNohOlv | 8002020 | 1b. Netto-omzet uit verkoop van handelsgoederen belast met laag tarief | W | C | altijd | Study books (9%) |
| 8900 | Overige opbrengsten | Other income | WOvbOvoOvo | 8213010 | Overige opbrengsten niet elders genoemd | W | C | altijd | Lotteries at a gala (fiscal-scope), small incidental income |

### Rubriek 9: financiële posten en vpb (2)

| Nummer | Naam (NL) | Name (EN) | RGS code | RGS referentienummer | RGS omschrijving | B/W | D/C | Voorwaarde | Toelichting |
|---|---|---|---|---|---|---|---|---|---|
| 9000 | Rentebaten | Interest income | WFbeRlmObr | 8402020 | Rentebaten bankrekeningen | W | C | altijd | Interest on bank and savings |
| 9200 | Vennootschapsbelasting | Corporate income tax | WBelBgrBgr | 9101010 | Belastingen uit huidig boekjaar | W | D | vpb-plichtig | Vpb over the onderneming part (Wet Vpb 1969 art. 2 lid 8) |
## Decisions (owner, 2026-12-15)

1. **Mollie-saldo** on `BVorTusTon` under the vorderingen, never the kruisposten under liquide middelen (see above).
2. **Contributie** on `WOvbSgbBvlBvl` Bijdragen van leden (OZW), not `WOvbBueCtb` Contributies, which sits under fondsenwerving.
3. **Bar revenue in two accounts by tariff** (8400 hoog, 8410 laag), because the `WOmz` codes carry a tariff in their name; the btw rubriek still comes from the btw code on each line.
4. **No bijzondere baten en lasten accounts.** RGS 3.9 has no extraordinary-items code, so such accounts would land in the operating result anyway.
5. **Eten en drinken at activities** on `WBedOrgWrc` (Bedrijfsrestaurant en verstrekkingen consumpties werkvloer); RGS has no categorial code for event catering.
6. **The cut.** Left out to stay under 80, each one a click to enable: Kas bar, Voorziening oninbare vorderingen and its dotatie, Terug te betalen subsidies, Btw-afdracht, Tussenrekening beginbalans, a second bestemmingsreserve, Inschrijfgeld, Kaartverkoop (`WOvbLpdLpdRec` Recettes), Lidmaatschappen (`WBedKanCea`), Website apart (`WBedVkkWeb`), Notariskosten, Giften, a second insurance account.

## Choices made on the sources

The penningmeester can change each of these per vereniging; the default follows the RGS tree.

1. Balans accounts map at level 4 and a posting line carries the level-5 mutatie code, which the verloopoverzicht of eigen vermogen and vaste activa needs.
2. Algemene reserve on `BEivOvrAlr`, not `BEivSevVnk` Verenigingskapitaal, which has no selection flag.
3. Te betalen declaraties on `BSchOvsLed` Ledenrekeningen overige schulden; `BSchCreKcr` Kostencrediteuren fits when non-members also submit.
4. Debiteuren leden on `BVorOvrLek` Ledenrekeningen, apart from 1200 Debiteuren on `BVorDebHad`.
5. 8210 Bedrijfsevenementen on `WOmzNodOdh` (diensten hoog tarief); the tariff in the name does not set the btw, the btw code on the line does.
6. Subsidie universiteit on `WOvbOrsOsuSoo` (van overige overheden) and gemeente on `WOvbOrsOsuSov` (van overheden); RGS does not define the split further.
7. Kascommissie costs on `WBedOrgKvt` Kosten van toezicht.
8. 1260 Rekening-courant bestuursleden is one account on the debit code `BVorOvrRcb`; the balance report shows a credit balance under `BSchOvsRcb`, the same way an omslagcode works.

## Verification

`scripts/rgs/check-default-chart.py` reads `Totaal-RGS3.9-def` and `MKB-RGS3.9-def` from the workbook and checks each row of the CSV:

- the RGS code exists and is not marked `Inactief`;
- the referentienummer matches (the workbook stores some as numbers, so both sides are zero-padded to seven digits before comparing);
- the omschrijving equals the workbook's "Omschrijving (verkort)";
- D/C equals the workbook's D/C, and B/W equals the first letter of the code;
- the level is 4 or 5; a W code has no children; a balans code may have level-5 children (reported);
- the number has 4 digits, is unique, and its first digit fits the side (0 to 3 balans, 4 to 9 W&V);
- the total lies between 50 and 80.

It prints the selection flags and MKB membership per row. A negative run with `BLimKru` (level 3), `WBedHuiGwe` (W code with children) and a wrong referentienummer and D/C failed all three as expected.

Run: `python3 -I scripts/rgs/check-default-chart.py <path>/Definitieve_versie_RGS_3.9.xlsx docs/research/default-chart-of-accounts.csv` (needs openpyxl). Output on the list:

```text
PASS 0100 BMvaBeiVvp      8 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 0110 BMvaBeiCae      6 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 0500 BEivOvrAlr      26 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,Zorg,BV,OZW
PASS 0510 BEivBerBer      4 level-5 child codes (mutaties or detail); level 4; not in MKB sheet; flags: Uitgebr,Zorg,OZW-Coop-Sticht-FWO,Stichting,OZW,FWO
PASS 0590 BEivOreRvh      16 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,Zorg,BV,OZW
PASS 1000 BLimKasKas      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg,EZ/VOF,Afrek syst
PASS 1100 BLimBanRba      10 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg,EZ/VOF,Afrek syst
PASS 1110 BLimBanSpa      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1200 BVorDebHad      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Afrek syst,Uitbr5
PASS 1210 BVorOvrLek      level 4; in MKB sheet; flags: Basis,Uitgebr,WoCo,Zorg
PASS 1220 BVorTskTvs      level 4; in MKB sheet; flags: Uitgebr,WoCo,Zorg
PASS 1230 BVorOvaOoa      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 1240 BVorOvaVan      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1250 BVorOvrWbs      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1260 BVorOvrRcb      5 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,WoCo,Zorg,BV
PASS 1400 BSchCreHac      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg,Afrek syst
PASS 1410 BSchOvsLed      level 4; not in MKB sheet; flags: WoCo,WoCo
PASS 1420 BSchOpaNbi      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1430 BSchOpaVsu      level 4; not in MKB sheet; flags: Zorg,Zorg
PASS 1440 BSchOpaNtb      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1450 BSchOvsWaa      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 1600 BSchBepBtw      16 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 1610 BSchBepBoo      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 1650 BSchBepVpb      8 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,WoCo,Zorg,BV
PASS 2000 BLimKruSto      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg,Afrek syst
PASS 2010 BVorTusTon      2 level-5 child codes (mutaties or detail); level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 2020 BLimKruPib      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg,Afrek syst
PASS 2100 BVorTusTovTvp   level 5; in MKB sheet; flags: Uitgebr,WoCo,Nivo5,Uitbr5
PASS 3000 BVrdHanVoo      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg,Afrek syst
PASS 3010 BVrdHanVoo      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg,Afrek syst
PASS 4000 WBedHuiBeh      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4010 WBedOrgWrc      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4020 WBedVkkRev      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4030 WBedEemWdd      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4040 WBedEemKai      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4050 WBedVkkRel      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4090 WBedAlkOal      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4100 WBedEemOee      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4200 WBedHuiBeh      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4290 WBedHuiOhvOhv   level 5; not in MKB sheet; flags: WoCo,WoCo,Nivo5
PASS 4300 WBedKanDru      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4310 WBedKanDru      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4320 WBedKanSof      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4330 WBedVkkRea      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4400 WBedOrgOok      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4410 WBedOrgOok      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4420 WBedOrgKvt      level 4; in MKB sheet; flags: Basis,Uitgebr,WoCo,Zorg
PASS 4430 WBedVkkRep      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4440 WBedOrgLgv      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,Zorg
PASS 4500 WBedAssBea      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4600 WBedAdlBan      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4610 WBedAdlBan      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4620 WBedAdlKav      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,WoCo,Zorg
PASS 4630 WBedVkkAdd      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4650 WBedAdlNbo      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4700 WAfsAmvBei      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 4900 WBedAlkOal      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 7000 WKprInhInh      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Afrek syst
PASS 7010 WKprInhInh      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Afrek syst
PASS 7020 WKprInhInh      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Afrek syst
PASS 7090 WKprInhVrv      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,Afrek syst
PASS 8000 WOvbSgbBvlBvl   level 5; not in MKB sheet; flags: Uitgebr,OZW-Coop-Sticht-FWO,Nivo5,OZW
PASS 8020 WOvbSgbBvdBvd   level 5; not in MKB sheet; flags: Uitgebr,OZW-Coop-Sticht-FWO,Nivo5,OZW
PASS 8100 WOvbLpdLpdDnb   level 5; not in MKB sheet; flags: OZW-Coop-Sticht-FWO,Nivo5,OZW,FWO
PASS 8200 WOvbSpdSpd      level 4; not in MKB sheet; flags: OZW-Coop-Sticht-FWO,OZW
PASS 8210 WOmzNodOdh      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg
PASS 8300 WOvbOrsOsuSoo   level 5; not in MKB sheet; flags: OZW-Coop-Sticht-FWO,Nivo5
PASS 8310 WOvbOrsOsuSov   level 5; not in MKB sheet; flags: OZW-Coop-Sticht-FWO,Nivo5
PASS 8320 WOvbOrsOsuSpo   level 5; not in MKB sheet; flags: OZW-Coop-Sticht-FWO,Nivo5
PASS 8400 WOmzNohOlh      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg,Afrek syst
PASS 8410 WOmzNohOlv      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg,Afrek syst
PASS 8420 WOmzNohOlh      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg,Afrek syst
PASS 8430 WOmzNohOlv      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,Zorg,Afrek syst
PASS 8900 WOvbOvoOvo      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 9000 WFbeRlmObr      level 4; in MKB sheet; flags: Basis,Uitgebr,EZ/VOF,ZZP,WoCo,Zorg
PASS 9200 WBelBgrBgr      level 4; in MKB sheet; flags: Basis,Uitgebr,WoCo,Zorg,BV

accounts per rubriek: 0: 5, 1: 19, 2: 4, 3: 2, 4: 27, 7: 4, 8: 13, 9: 2
total 76 (target 50 to 80): PASS
selection columns in the workbook: Basis, Uitgebr, EZ/VOF, ZZP, WoCo, Zorg, Inactief, BB, Agro, WKR, EZ/VOF, BV, WoCo, Zorg, Bank, OZW-Coop-Sticht-FWO, Afrek syst, Nivo5, Uitbr5, Stichting, OZW, FWO, Coop
vereniging selection column: none
result: 76 pass, 0 fail
```
