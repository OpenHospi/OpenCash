<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Mollie

Ontvangt je vereniging betalingen van leden via Mollie, bijvoorbeeld voor contributie of tickets, dan leest OpenCash die betalingen, de uitbetalingen en de facturen van Mollie in. Het gaat om het eigen Mollie-account van de vereniging. Koppelen kan de penningmeester, nadat het OpenCash-team de vereniging heeft goedgekeurd.

## Koppelen

1. Open **Instellingen**, **Koppelingen**, kies de kaart van Mollie en kies **Koppelen**.
2. Log in bij Mollie en geef OpenCash alle gevraagde rechten.
3. Heeft je rekeningschema meer dan één rekening voor het Mollie-saldo, kies dan met **Rekening kiezen** de **Rekening Mollie-saldo**: de rekening die het geld bij Mollie bijhoudt.
4. Kijk bij **Ingelezen vanaf** de dag na. OpenCash leest het Mollie-saldo vanaf die dag; het stelt de eerste dag van het huidige boekjaar voor. Met **Wijzigen** pas je hem aan, tot er iets van Mollie geboekt is. Een latere dag vraagt een reden, want betalingen van daarvoor tellen dan niet mee.
5. Toont de pagina een **Beginsaldo** dat nog **Te boeken** is, kies dan de **Tegenrekening** en **Beginsaldo boeken**.

![Mollie met een beginsaldo dat nog te boeken is](/screenshots/nl/mollie-beginsaldo.webp)

Op de pagina van Mollie zie je daarna het saldo bij Mollie naast de boekhouding. Verschillen ze, dan staat het **Verschil** erbij.

![Mollie onder Koppelingen, met het saldo naast de boekhouding](/screenshots/nl/mollie.webp)

## Mollie in Te verwerken

Mollie verschijnt in [Te verwerken](./te-verwerken.md) in drie delen:

- **Mollie:** elke dag met betalingen is één voorstel. Open het voor de betalingen, terugbetalingen en chargebacks. Elke betaling krijgt de rekening die je onthield voor haar betaallink of website, of de vorige keuze. Pas de rekening aan, vink **Onthouden** aan voor de volgende keer en kies **Bevestigen**.
- **Mollie-uitbetalingen:** per uitbetaling de opbrengst, de kosten die Mollie inhield en het uitbetaalde bedrag. Kies **Kosten boeken**. De bankregel van de uitbetaling stelt daarna het Mollie-saldo voor.
- **Mollie-facturen:** een btw-plichtige vereniging trekt de btw op de maandfactuur van Mollie af met **Btw aftrekken**.

Bewegingen die OpenCash niet boekt, zoals een niet-gemachtigde incasso, staan apart. Boek ze zelf en kies **Afgehandeld**.

## Automatisch boeken

Zet de penningmeester **Automatisch boeken** aan, dan boekt OpenCash elke afgelopen dag, uitbetaling en factuur van Mollie zelf zodra elke regel een rekening heeft. Wat niet compleet is, blijft in Te verwerken. Zo'n boeking toont **OpenCash automatisch** en wie het aanzette. Is die persoon geen penningmeester meer, dan staat Automatisch boeken stil tot een penningmeester het weer aanzet.

## Mollie en Congressus

Gebruikt Congressus jullie Mollie-account voor de betaling van facturen, kies dan bij **Websiteprofiel van Congressus** dat profiel en kies **Profiel opslaan**. Met een [Congressus](./congressus.md)-koppeling boekt OpenCash die betalingen dan op Debiteuren, zodat ze de factuur betalen en niet nog een keer als opbrengst tellen. De [relatie](./relaties.md) van het lid komt vanzelf op nul: de boeking van de factuur, of de eerstvolgende Mollie-dag, haalt wat het lid via Mollie betaalde van zijn openstaande post af.

## Ontkoppelen

Kies **Ontkoppelen**. OpenCash trekt zijn toegang bij Mollie in. Wat al geboekt is, blijft staan.
