<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Overstappen van een ander pakket

Kom je van een ander boekhoudpakket, dan neem je je rekeningschema, beginbalans en boekingen mee met een XML Auditfile Financieel, het XAF-bestand dat elk pakket voor de Belastingdienst maakt.

::: warning Lees het XAF-bestand in voordat je iets boekt
OpenCash leest een XAF-bestand alleen in zolang je eerste boekjaar nog geen enkele boeking heeft. Boek dus niets, ook geen bankregel of beginbalans, voordat de overstap bevestigd is. Zolang het kan, staat **Overstappen van een ander pakket?** bovenaan **Aan de slag** op het overzicht.
:::

## Welke bestanden

- Het **XAF van het laatst afgesloten boekjaar**, voor de beginbalans en de cijfers van vorig jaar.
- Stap je midden in het boekjaar over, ook het **XAF van dit boekjaar**, tot de dag voor je eerste dag in OpenCash.

Kies bij het exporteren altijd **versie 4.0**. Vanaf 1 januari 2027 accepteert de Belastingdienst alleen XAF 4.0, en OpenCash leest alleen die versie. Biedt je pakket alleen 3.2 of ouder, dan zegt OpenCash dat bij het inlezen.

## Het XAF-bestand maken

Elk pakket heeft eigen schermen. Volg de hulppagina van je pakket; hieronder staat waar de export zit.

| Pakket | Waar | Hulppagina |
|---|---|---|
| Moneybird | **Instellingen**, **Boekhouding**, **Boekhouding exporteren**, **Auditfile**. Het bestand komt onder het belletje rechtsboven. Maak het vóór de jaarafsluiting in Moneybird, anders kan de resultatenrekening ontbreken. | [Auditfile](https://www.moneybird.nl/helpcenter/nl/articles/207972-auditfile) |
| e-Boekhouden.nl | **Beheer**, **Exporteren**, **Auditfile**. Kies het boekjaar, de indeling en de versie. | [Auditfile](https://www.e-boekhouden.nl/boekhoudtermen/auditfile) |
| SnelStart | In SnelStart Web: **Bestanden downloaden**, kies het boekjaar en vink **Auditfiles** aan. Je krijgt binnen 24 uur een mail met de link. In SnelStart Polaris kom je er via het tandwiel en **Auditfile**. | [Bestanden downloaden](https://kennispleinweb.snelstart.nl/nl/bestanden-en-bijlagen-downloaden-in-snelstart-web) |
| Exact Online | Zoek in de kennisbank van Exact Online naar "auditfile". | [Kennisbank](https://support.exactonline.com/community/s/article/All-All-HNO-Reference-general-importexport-gen-impexp-auditfilefrr?language=nl) |
| Visma eAccounting | **Exporteer Auditfile**. eAccounting maakt XAF 4.0. | [Productnieuws](https://eaccounting.nl/productnieuws/exportbestand-auditfile-bijgewerkt-naar-versie-xaf-4.0) |
| Conscribo | **Instellingen**, **Inrichting**, **Backup en import**, kies een XAF-formaat en **Maak backup**. | [XAF exporteren](https://www.conscribo.nl/handleiding/Conscribo_algemeen/Inrichting_en_beheer/de_boekhouding_exporteren_naar_xaf_formaat.html/) |

## Inlezen

Lees de bestanden in op de pagina **Beginbalans**; zie [Overstappen vanuit een ander pakket](./beginbalans.md#overstappen-vanuit-een-ander-pakket).

Relaties, openstaande posten en documenten komen niet mee uit het XAF-bestand. Bewaar de export van je oude pakket, met de bonnen en facturen, bij je administratie.
