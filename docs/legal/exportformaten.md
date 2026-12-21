<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Export en overstappen

Wat je uit OpenCash kunt halen, in welke formaten, en hoe je overstapt. Dit is het register dat de Data Act vraagt (Verordening (EU) 2023/2854, art. 26 onder b).

## Rapporten

Onder Rapporten download je elk rapport van een boekjaar als Excel, CSV of PDF. De kolommen:

| Rapport | Kolommen |
|---|---|
| Grootboek | Rekening, Soort, Eindsaldo |
| Grootboek van één rekening | Omschrijving, Datum, Boeking, Kostenplaats, Debet, Credit, Saldo |
| Saldibalans | Rekening, Soort, Debet, Credit |
| Balans | Rekening, Bedrag, Vorig jaar |
| Staat van baten en lasten | Rekening, Soort, Bedrag, Vorig jaar |
| Kostenplaatsen | Kostenplaats, Realisatie Baten, Realisatie Lasten, Saldo. Met een begroting staan Baten en Lasten van elke getoonde begroting ervoor, en Verschil t.o.v. begroting in plaats van Saldo. |
| Eén kostenplaats | Subkostenplaats, Baten, Lasten, Saldo |
| Btw-overzicht | Rubriek, Omzet, Btw, Omzet in de aangifte, Btw in de aangifte |

De bestandsnaam is de naam van het rapport en het boekjaar, zoals `Saldibalans 2026-2027.csv`; bij het btw-overzicht het tijdvak. Kies je Engels als taal, dan zijn de namen en kolommen Engels.

| Formaat | Norm | Zo staat het erin |
|---|---|---|
| CSV | RFC 4180 | UTF-8, komma's, de kolomnamen op de eerste regel. Bedragen in euro's met een punt: `-1234.05`. Datums als `2026-10-01` (ISO 8601). Tekst die met `=`, `+`, `-` of `@` begint, krijgt een `'` ervoor, zodat een spreadsheet er geen formule van maakt. |
| Excel | Office Open XML (ECMA-376), `.xlsx` | Eén werkblad: rapport en boekjaar in A1, de kolomnamen op rij 3. Bedragen zijn getallen met twee decimalen. |
| PDF | PDF (ISO 32000-1) | A4, met de bedragen zoals in de app: `€ 1.234,05`. |

## Documenten

Onder Documenten download je elk document: een PDF zoals je hem uploadde, een foto als JPEG.

## Volledige export per boekjaar

Onder Instellingen, Export en opzeggen downloadt de penningmeester of een bestuurslid alles wat OpenCash van één boekjaar bewaart als één ZIP-bestand, `OpenCash 2026-2027.zip`. Elke download staat in het auditlog. De ZIP bevat:

| Bestand | Inhoud |
|---|---|
| `LEESMIJ.txt` | Uitleg in het Nederlands en het Engels |
| `boekjaar.csv`, `perioden.csv` | Het boekjaar en zijn maanden |
| `rekeningen.csv`, `rgs-koppeling.csv` | Het rekeningschema en de RGS-code van elke rekening in dit boekjaar |
| `beginbalans.csv` | Het saldo van elke rekening aan het begin van het boekjaar |
| `boekingsregels.csv` | Elke regel van elke boeking, met de docref van de documenten |
| `totalen.csv` | Debet, credit en saldo per rekening en kostenplaats |
| `btw-codes.csv` | De btw-tarieven met hun geldigheid |
| `kostenplaatsen.csv`, `kostenplaatsgroepen.csv`, `subkostenplaatsen.csv`, `begrotingen.csv`, `begrotingsregels.csv` | De kostenplaatsen en de begroting per kostenplaats |
| `bankrekeningen.csv`, `bankafschriften.csv`, `bankregels.csv`, `bankbestanden.csv` | De bankrekeningen met hun IBAN, de ingelezen afschriften en hun regels |
| `declaraties.csv` | Elke declaratie met een uitgave in dit boekjaar, ook de open en afgewezen: id, ingediend_door, ingediend_op, datum, omschrijving, bedrag, iban, rekeninghouder, nieuw_iban, docref van de bon, status, soort, kostenplaats, subkostenplaats, besloten_door, besloten_op, reden van een afwijzing, boeking, uitbetaald_in. Een afgewezen declaratie verliest na 12 maanden bon en IBAN, en staat dan zonder in de export |
| `ontvangers.csv`, `ontvanger-jaren.csv`, `betalingen-aan-personen.csv`, `vrijwilligersregeling.csv` | Het register Betalingen aan personen: elke ontvanger met naam en, bij uitbetalingen aan derden, adres en geboortedatum; per kalenderjaar "21 of ouder"; elke betaling in dit boekjaar met datum, bedrag, maanden, soort en minuten; en per kalenderjaar de grond voor de vrijwilligersregeling en of de vereniging inhoudingsplichtig is |
| `gebruikers.csv`, `rollen.csv` | Wie in OpenCash werkte, met naam en e-mailadres |
| `auditlog.csv` | Elke wijziging, met de hash van de keten |
| `index.csv` | Elk document met zijn boeking |
| `rapporten/` | Balans, staat van baten en lasten, grootboek, saldibalans en kostenplaatsen als PDF |
| `documenten/` | De documenten, met hun docref als naam |
| `bankbestanden/` | De afschriften zoals de bank ze leverde |
| `auditfile.xaf` | Het boekjaar als XML Auditfile Financieel 4.0 (XAF) van de Belastingdienst, die andere boekhoudpakketten inlezen. Niet bij een boekjaar dat over drie kalenderjaren loopt, want XAF 4.0 kent dat niet. |
| `MANIFEST.sha256` | Een SHA-256-controlegetal per bestand (`sha256sum -c`) |

De CSV-bestanden volgen dezelfde regels als hierboven. De export vervangt niet de op papier gestelde balans en staat van baten en lasten (BW 2:10 lid 4).


## Overstappen

Zo staat het in artikel 15 en 16 van de verwerkersovereenkomst (Data Act art. 25):

1. Het bestuur kiest een einddatum onder Instellingen, Export en opzeggen. Er is geen opzegtermijn en het kost niets.
2. Tot die dag werkt alles. Daarna kun je nog 30 dagen alles bekijken en downloaden, maar niets wijzigen.
3. Wij helpen met vragen, ook van wie jullie helpt overstappen.
4. Daarna verwijderen wij alles: eerst de sleutel van jullie vereniging, dan de gegevens. Back-ups zijn binnen 35 dagen leeg.

## Waar de gegevens staan

Dit vraagt de Data Act in art. 28.

- **Rechtsgebied:** de servers, de database, de sleutels en de back-ups staan bij Hetzner Online GmbH in Duitsland (Falkenstein en Neurenberg), in de EU. Stichting OpenHospi valt onder Nederlands recht.
- **Maatregelen:** elke vereniging heeft een eigen sleutel, in een sleutelkluis op onze eigen server. Foutmeldingen, die via een bedrijf buiten de EU kunnen gaan, bevatten geen namen, bedragen of boekingen. E-mail, die ook buiten de EU kan gaan, noemt waar dat hoort de omschrijving en het bedrag, bijvoorbeeld van een declaratie (bijlage III en IV van de verwerkersovereenkomst). Een vordering van een overheid controleren wij eerst, en wij geven nooit meer dan moet (artikel 14 van de verwerkersovereenkomst).
