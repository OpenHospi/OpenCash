<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Gebruikers en rollen

Iedereen heeft één rol in de vereniging, of geen. Je ziet ze bij **Instellingen**, **Gebruikers en rollen**. De kascommissie ziet deze pagina niet.

| Rol | Wat diegene doet |
|---|---|
| Penningmeester | Leest en boekt alles, stelt de boekhouding in, wijzigt rollen. Er is altijd minstens één penningmeester. |
| Bestuur | Leest alles. Boekt alleen met **Mag boeken**. |
| Aspirant-penningmeester | Leest alles wat de penningmeester leest en wijzigt niets. |
| Kascommissie | Leest de hele administratie zolang de benoeming door de ALV loopt, en wijzigt niets. |
| Declaratie-indiener | Een lid zonder rol: dient [declaraties](./declaraties.md) in en ziet geen boekhouding. |

Wie een rol heeft, logt in met een passkey of beveiligingssleutel. Logt diegene in via de inlog van de vereniging met alleen een wachtwoord, dan vraagt OpenCash daarna ook de passkey.

## Iemand uitnodigen

De penningmeester en elk bestuurslid kunnen uitnodigen.

![Gebruikers en rollen in de instellingen](/screenshots/nl/gebruikers-en-rollen.webp)

1. Kies **Uitnodigen**.
2. Vul **Naam** en **E-mailadres** in en kies een **Rol**.
3. Bij de kascommissie vul je ook **Benoemd door de ALV op** in. Een bestuurslid kan niet in de kascommissie.
4. Kies **Uitnodigen**.

De rij toont **Uitgenodigd** tot diegene een passkey heeft gemaakt. Is de link verlopen, kies dan **Uitnodiging opnieuw sturen** in het menu **...**. De oude link werkt daarna niet meer.

## Leden uitnodigen

Wil je leden laten declareren, kies dan **Lijst of CSV**. Plak de e-mailadressen, één per regel, met of zonder naam, of kies een CSV-bestand, en kies **Uitnodigingen sturen**. Ieder krijgt een uitnodiging zonder rol. Wie al een rol of passkey heeft, slaat OpenCash over.

Logt je vereniging in via Congressus met de API-sleutel, of staat bij een domein **Iedereen met een @domein-account mag declaraties indienen** aan, dan hoef je leden niet uit te nodigen. Zolang die schakelaar van een domein aan staat, is **Lijst of CSV** er niet. Zie [Inloggen via je vereniging](./inloggen-via-je-vereniging.md) en [Congressus](./congressus.md).

## Mag boeken

Wie mag boeken, kan **Mag boeken** aanzetten bij een bestuurslid dat mee boekt, zoals een vice-penningmeester. Zet het weer uit als dat niet meer nodig is.

## Een rol wijzigen of intrekken

Alleen de penningmeester wijzigt of trekt een rol in, via het menu **...** van de rij. Een lid zonder rol geef je daar een rol met **Rol geven**. Wie geen rol meer heeft, blijft lid en kan declaraties indienen. De laatste penningmeester en je eigen rol als penningmeester kun je niet intrekken; draag je account over aan je opvolger.

Wie een andere rol krijgt, wordt overal uitgelogd en logt in met de nieuwe rol.

## Een nieuwe penningmeester

De penningmeester of een bestuurslid kiest bij een bestuurslid of de aspirant-penningmeester **Voordragen als penningmeester**. Een tweede bestuurslid kiest daarna **Bevestigen als penningmeester**.

## Bestuurswissel: een account overdragen

Bij een bestuurswissel neemt het nieuwe bestuur de accounts van de rollen over.

1. De penningmeester kiest in het menu **...** van de rij **Overdragen aan een nieuwe persoon**.
2. Vul de **Naam van de nieuwe persoon** in. Het e-mailadres blijft hetzelfde, bijvoorbeeld penningmeester@ van je vereniging.

De passkeys, herstelcodes, sessies en de koppeling met de inlog van je vereniging vervallen. Het adres krijgt een nieuwe uitnodiging en de rol blijft. Logt het account in via jullie eigen inlog, zoals Google Workspace, wijzig dan daar zelf het wachtwoord.

Het account van een penningmeester draag je over met twee mensen: één bestuurslid kiest **Overdracht voorstellen**, een tweede bevestigt. Als bestuurslid draag je je eigen account over onder **Mijn account**, **Passkeys**, bij **Account overdragen**.

Bij het overdragen van het account van een penningmeester toont het venster onder **Zo staat het ervoor** wat nog openstaat, zoals op het [Overzicht](./overzicht.md). Niets hoeft eerst af en niets houdt de overdracht tegen. De concepten blijven bij het account en gaan mee naar de nieuwe persoon.

Houden minder dan twee mensen de rol van penningmeester of bestuur, dan waarschuwt de pagina: **Geef minstens twee mensen toegang**.

## Passkeys van iemand resetten

Is iemand zijn passkeys en herstelcodes kwijt, dan kiest de penningmeester **Passkeys resetten**. Alle passkeys en herstelcodes vervallen, alle sessies eindigen en diegene krijgt een nieuwe uitnodiging met dezelfde rol. Voor de passkeys van een penningmeester stelt een bestuurslid de reset voor en bevestigt een tweede bestuurslid binnen 7 dagen.

## Hardwaresleutel voor elke rol

Zet de penningmeester bij **Instellingen**, **Inloggen**, onder **Hardwaresleutel** de schakelaar **Verplicht voor elke rol** aan, dan logt elke rol in met een hardwaresleutel of een andere passkey zonder back-up. Wie er nog geen heeft, voegt er een toe voordat hij verder kan. Het bestuur krijgt een e-mail.
