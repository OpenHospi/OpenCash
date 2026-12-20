<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Te verwerken

Onder **Boekingen**, **Te verwerken** wacht alles wat nog een boeking moet krijgen: de regels van je [bankafschriften](./bank.md) en van [Ponto](./ponto.md), de terugkerende boekingen, de dagen van [Mollie](./mollie.md) en de facturen van [Congressus](./congressus.md). Iedereen met een rol ziet de lijst; de penningmeester verwerkt hem.

![De pagina Te verwerken met bankregels](/screenshots/nl/te-verwerken.webp)

## Een bankregel boeken

Bij elke regel staat de **Tegenpartij** en, als OpenCash er een heeft, een **Voorstel**: de relatie van het IBAN met haar openstaande post, een terugkerende boeking, een Congressus-incasso of de uitbetaling van declaraties.

1. Kies **Boeken**.
2. Kies de **Tegenrekening**, en bij een baten- of lastenrekening de **Kostenplaats**. Is de vereniging btw-plichtig, kies dan ook de btw zoals bij [Boeken](./boeken.md#btw).
3. Kent OpenCash het IBAN nog niet, dan maak je met **Nieuwe relatie** in één klik een [relatie](./relaties.md) van de tegenpartij.
4. Pas de **Omschrijving** aan als dat nodig is en kies **Boeken**.

Heb je de bon al geüpload, koppel hem dan vanuit [Documenten](./documenten.md#koppelen-aan-een-bankregel): dat boekt de regel en voegt de bon toe in één stap.

Weet je nog niet waar een regel hoort, boek hem dan op **Nog te verwerken**. Dat is een tussenrekening: zolang er een bedrag op staat, toont Te verwerken dat bovenaan. Boek de regel later alsnog goed met een memoriaal.

## Bijzondere regels

- **Mogelijk dubbel:** een regel met dezelfde datum, hetzelfde bedrag en dezelfde tegenpartij is al ingelezen. Kies **Is dubbel** of **Beide houden**.
- **In een andere valuta:** vul het **Bedrag in euro** in dat de bank afschreef of bijschreef, en boek de regel.
- **Gewijzigd door de bank:** de bank paste een geboekte regel aan. Je ziet de oude en de nieuwe waarde. Corrigeer de boeking als dat nodig is en kies **Gezien**.

## Terugkerende boekingen

Op de datum van een [terugkerende boeking](./boeken.md#kopieren-en-herhalen) staat ze hier klaar. Kies **Boeken als** om het formulier te openen, of **Overslaan**. Komt de betaling op de bank binnen, dan stelt de bankregel de terugkerende boeking voor.
