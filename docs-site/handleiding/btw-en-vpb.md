<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Btw en vpb

OpenCash maakt de cijfers voor je btw-aangifte. De aangifte zelf doe je bij de Belastingdienst; OpenCash dient niets in. De penningmeester stelt alles in bij **Instellingen**, **Btw en vpb**.

## Btw-status

Een vereniging is btw-plichtig, zit in de kleineondernemersregeling (KOR) of is niet btw-plichtig. Wat je bij de aanmelding koos, is de status vanaf het eerste boekjaar.

![Btw en vpb in de instellingen](/screenshots/nl/btw-instellingen.webp)

1. Kies bij **Btw-status** de knop **Wijzigen**.
2. Kies een **Ingangsdatum**.
3. Kies **Btw-plichtig**, **KOR** of **Niet btw-plichtig**.
4. Kies **Status vastleggen**.

Een eerdere status blijft gelden voor boekingen van vóór de ingangsdatum. Heeft de vereniging meer dan één status gehad, dan toont een tabel onder **Btw-status** de geschiedenis. Alleen bij de status btw-plichtig vraagt een boeking om een btw-tarief (zie [Boeken](./boeken.md#btw)).

Is de vereniging btw-plichtig of zit ze in de KOR, dan vul je onder **Btw-nummers** het **Btw-id** en het **Omzetbelastingnummer** van de Belastingdienst in en kies je **Opslaan**. Laat je een veld leeg, dan haalt OpenCash dat nummer weg. OpenCash controleert het btw-id bij VIES, het systeem van de EU. Kent VIES het niet, dan bewaart OpenCash het toch, met een waarschuwing.

## Vpb, voorraad en boekverkoop

Onder **Extra rekeningen** zet je aan wat voor je vereniging geldt. Een vereniging die niet btw-plichtig is, ziet alleen **Vpb-plichtig**.

- **Vpb-plichtig:** alleen als de vereniging een onderneming drijft. Dan verschijnen de rekeningen voor de vennootschapsbelasting.
- **Voorraad** en **Boekverkoop:** dan verschijnen de rekeningen daarvoor.

OpenCash maakt geen vpb-aangifte. De Balans en de Staat van baten en lasten geven de cijfers voor je eigen aangifte.

## Het btw-overzicht

Onder **Rapporten**, **Btw** kies je het **Tijdvak**. Je ziet de rubrieken van de aangifte met de omzet en de btw, zoals de Belastingdienst ze voor dat jaar indeelt, en het **Totaal te betalen/terug te vragen**. Elk bedrag staat er in hele euro's, zoals je het in de aangifte invult: afgerond in het voordeel van de vereniging, dus omzet en verschuldigde btw naar beneden en voorbelasting naar boven. Het totaal volgt uit die afgeronde bedragen. Waar het afronden iets verandert, staat het exacte bedrag klein eronder. Klik op een bedrag voor de regels erachter. Exporteren kan naar Excel, CSV en PDF.

![Het btw-overzicht van een tijdvak](/screenshots/nl/btw-overzicht.webp)

## Een tijdvak als aangegeven markeren

Heb je de aangifte gedaan, open dan het tijdvak onder **Rapporten**, **Btw** en kies **Markeren als aangegeven**. Vul de datum bij **Aangegeven op** in en kies **Aangegeven**. Naast het tijdvak staat dan **Aangegeven op** met de datum. Een aangegeven tijdvak neemt geen nieuwe boekingen met btw meer aan. Een correctie gaat in de volgende aangifte of een suppletie. Met **Markering weghalen** maak je het ongedaan.

Stapte je vereniging over vanuit een ander pakket, dan staan de tijdvakken van vóór de overstap als **Elders ingediend, datum onbekend**.

## Herziening btw

Trok de vereniging btw af op een vast activum, dan kijk je elk jaar van de herzieningstermijn of dat nog klopt. Zie [Vaste activa](./vaste-activa.md#herziening-btw).
