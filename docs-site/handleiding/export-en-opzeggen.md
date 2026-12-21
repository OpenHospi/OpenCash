<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Export en opzeggen

## De volledige export

Bij **Instellingen**, **Export en opzeggen** download je alles van een boekjaar in één ZIP-bestand: kies rechtsboven het boekjaar en kies **Downloaden**. Dat kunnen de penningmeester, het bestuur en de aspirant-penningmeester. Elke export staat in het logboek van de vereniging.

![Export in de instellingen](/screenshots/nl/export.webp)

Het bestand bevat:

- het grootboek en de andere tabellen als CSV, en de rapporten als PDF;
- de documenten, met een `index.csv`;
- de declaraties en het register van betalingen aan personen;
- bij een btw-plichtige vereniging het btw-overzicht van elk tijdvak;
- `auditfile.xaf`: het boekjaar als XML Auditfile Financieel, dat elk ander boekhoudpakket inleest;
- in het eerste boekjaar het XAF-bestand uit je vorige pakket;
- een `LEESMIJ` en een `MANIFEST.sha256` met de controlegetallen.

De pagina [opencash.nl/juridisch/export](https://opencash.nl/juridisch/export) beschrijft elke kolom en elk formaat.

## Opzeggen

Wil je vereniging stoppen met OpenCash, dan kiest een bestuurslid de laatste dag.

1. Kies bij **Opzeggen** de **Einddatum**.
2. Vink aan: **De vereniging bewaart haar administratie zelf, 7 jaar lang**. De wet legt die bewaarplicht bij de vereniging.
3. Kies **Opzeggen**.

Het bestuur en het algemene e-mailadres van de vereniging krijgen een e-mail, en elke pagina toont de datum. Tot die dag werkt alles. Elk bestuurslid kan de datum verzetten: kies een nieuwe **Einddatum**, vink de bewaarplicht opnieuw aan en kies **Einddatum verzetten**. Met **Opzegging intrekken** trek je de opzegging in.

Na de einddatum kun je nog 30 dagen alles lezen en exporteren. Download in die tijd de export van elk boekjaar: daarna is dat jullie enige kopie.

In die 30 dagen kan elk bestuurslid de opzegging nog intrekken met **Opzegging intrekken**. Alles werkt dan meteen weer, ook de koppelingen. Intrekken, voor of na de einddatum, mailt het bestuur en het algemene e-mailadres wie de opzegging introk en dat de vereniging blijft. Dat kan niet bij een vereniging die OpenCash heeft afgewezen of beperkt, of waarvan de vereffening is afgelopen.

![Opzegging intrekken in de 30 dagen alleen lezen](/screenshots/nl/opzegging-intrekken.webp)

Na die 30 dagen verwijdert OpenCash de administratie vanzelf, de sleutel eerst. Je krijgt daarvan een bevestiging. De back-ups verlopen binnen 35 dagen daarna.

Wordt de vereniging ontbonden, dan werkt OpenCash door tijdens de vereffening. Na het eind van de vereffening heeft de vereffenaar 90 dagen voor de export.

## Bewaren en verwijderen

Zolang je vereniging OpenCash gebruikt, bewaart OpenCash elk boekjaar 7 jaar na het eind ervan, en daarna nog een jaar. Daarna verwijdert OpenCash het boekjaar met zijn documenten en bankbestanden. Drie maanden ervoor krijgt het bestuur één melding, met de datum waarop of waarna het gebeurt. Een document dat langer actueel is, zoals een lopend contract, blijft langer (zie [Documenten](./documenten.md#bewaren)).

Logt 24 maanden niemand met een rol in, dan krijgt het bestuur één melding. De koppeling met Mollie stopt dan en OpenCash leest Congressus niet meer in. De rest blijft werken, en er wordt niets eerder verwijderd. Logt iemand met een rol weer in, dan leest OpenCash Congressus weer in.

Er wordt nooit iets verwijderd zolang er een bevel loopt om gegevens te bewaren.
