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
| Btw-overzicht | Rubriek, Omzet, Btw |

De bestandsnaam is de naam van het rapport en het boekjaar, zoals `Saldibalans 2026-2027.csv`; bij het btw-overzicht het tijdvak. Kies je Engels als taal, dan zijn de namen en kolommen Engels.

| Formaat | Norm | Zo staat het erin |
|---|---|---|
| CSV | RFC 4180 | UTF-8, komma's, de kolomnamen op de eerste regel. Bedragen in euro's met een punt: `-1234.05`. Datums als `2026-10-01` (ISO 8601). Tekst die met `=`, `+`, `-` of `@` begint, krijgt een `'` ervoor, zodat een spreadsheet er geen formule van maakt. |
| Excel | Office Open XML (ECMA-376), `.xlsx` | Eén werkblad: rapport en boekjaar in A1, de kolomnamen op rij 3. Bedragen zijn getallen met twee decimalen. |
| PDF | PDF (ISO 32000-1) | A4, met de bedragen zoals in de app: `€ 1.234,05`. |

## Documenten

Onder Documenten download je elk document: een PDF zoals je hem uploadde, een foto als JPEG.

## Wat er nog komt

- **Binnenkort:** de volledige export per boekjaar als één ZIP-bestand, met alles uit bijlage V van de [verwerkersovereenkomst](/juridisch/verwerkersovereenkomst). Deze pagina noemt dan elk bestand en zijn kolommen.
- **Binnenkort:** de Auditfile Financieel (XAF), die andere boekhoudpakketten inlezen.

## Overstappen

Zo staat het in artikel 15 en 16 van de verwerkersovereenkomst (Data Act art. 25):

1. Het bestuur kiest een einddatum. Er is geen opzegtermijn en het kost niets.
2. Tot die dag werkt alles. Daarna kun je nog 30 dagen alles bekijken en downloaden, maar niets wijzigen.
3. Wij helpen met vragen, ook van wie jullie helpt overstappen.
4. Daarna verwijderen wij alles: eerst de sleutel van jullie vereniging, dan de gegevens. Back-ups zijn binnen 35 dagen leeg.

## Waar de gegevens staan

Dit vraagt de Data Act in art. 28.

- **Rechtsgebied:** de servers, de database, de sleutels en de back-ups staan bij Hetzner Online GmbH in Duitsland (Falkenstein en Neurenberg), in de EU. Stichting OpenHospi valt onder Nederlands recht.
- **Maatregelen:** elke vereniging heeft een eigen sleutel, in een sleutelkluis op onze eigen server. Foutmeldingen en e-mail, die via bedrijven buiten de EU kunnen gaan, bevatten geen bedragen of boekingen. Een vordering van een overheid controleren wij eerst, en wij geven nooit meer dan moet (artikel 14 van de verwerkersovereenkomst).
