<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Jaarafsluiting

Op het eind van het boekjaar maak je de boeken af, sluit je het boekjaar en maak je de jaarstukken voor de ALV. Open **Jaarafsluiting** en kies rechtsboven het boekjaar. Iedereen met een rol ziet de pagina; de penningmeester werkt haar af.

<video controls preload="metadata" width="1440" height="900" aria-label="Video: de punten van het jaareinde afvinken en het boekjaar afsluiten">
  <source src="/videos/nl/jaarafsluiting.webm" type="video/webm">
  <track kind="captions" src="/videos/nl/jaarafsluiting.vtt" srclang="nl" label="Nederlands" default>
</video>

## De punten van het jaareinde

De pagina toont de punten die bij een jaareinde horen:

![De pagina Jaarafsluiting](/screenshots/nl/jaarafsluiting.webp)

- Te verwerken is leeg
- Kas geteld (zie [Kas en kasopname](./kas.md))
- Voorraad geteld, alleen als jullie voorraad hebben
- Open debiteuren nagelopen
- Overlopende posten geboekt
- Afschrijvingen geboekt (zie [Vaste activa](./vaste-activa.md#afschrijven))
- Resultaatbestemming geboekt

Bij elk punt staat wat OpenCash weet, zoals het aantal regels in Te verwerken of wanneer de kas geteld is, met het pijltje › naar de pagina. De penningmeester vinkt de andere punten af als ze klaar zijn; Te verwerken is leeg volgt de lijst zelf. Een punt blokkeert nooit.

## Resultaatbestemming

Onder **Resultaatbestemming** verdeel je het **Resultaat** van het boekjaar over de reserves: een toevoeging aan of onttrekking aan een bestemmingsreserve. De rest gaat naar de algemene reserve. Kies **Resultaatbestemming boeken**.

## Reserves

Het rapport **Reserves** onder **Rapporten** toont elke reserve met haar verloop per boekjaar.

- **Doel en besluit:** leg het doel van een bestemmingsreserve vast, wie het besloot (ALV of Bestuur) en wanneer.
- **Vrijval of herbestemming:** laat een bestemmingsreserve vrijvallen naar de algemene reserve, of geef haar een ander doel. Vul het bedrag, de **Datum ALV-besluit** en de **Reden** in en kies **Overboeking vastleggen**. Het resultaat verandert daar niet door.

## Het boekjaar afsluiten

Kies **Boekjaar afsluiten**. Daarna neemt het boekjaar geen nieuwe boekingen aan. Staan er nog punten open, of klopt het Mollie-saldo niet met de boekhouding, dan vraagt OpenCash waarom je toch afsluit. Moet er later toch iets bij, heropen het boekjaar dan bij [Boekjaren](./rekeningschema-en-boekjaren.md#boekjaren).

## ALV-overzicht

Onder **ALV-overzicht** kies je **Exporteren** en dan **PDF** of **Excel**. Dat is hetzelfde document als onder [Rapporten](./rapporten.md#alv-overzicht): de jaarstukken en de begroting naast de realisatie, met een pagina om te tekenen. De bestuurders tekenen op papier en bewaren dat zelf.

Met **Grondslagen aanpassen** herschrijf je de tekst over de grondslagen; laat je hem leeg, dan gebruikt OpenCash de standaardtekst.

## De termijn voor de ALV

Bovenaan staat tot wanneer de jaarstukken op de ALV moeten: zes maanden na het boekjaar (BW 2:48 lid 1), of het aantal maanden uit jullie statuten dat je bij **Termijn** invult. Verlengt de ALV de termijn, kies dan **Termijn**, vul onder **Verlenging door de ALV** **Verlengd tot** en de **Datum van de ALV** in en kies **Opslaan**.

Heeft de ALV de jaarstukken vastgesteld, leg dat dan vast met **Vaststellen** bij [Boekjaren](./rekeningschema-en-boekjaren.md#boekjaren).
