<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Procedure: een datalek, en de jaarlijkse samenvatting

> **Concept, nog niet vastgesteld.** Versie van 18 december 2026. Geen jurist heeft deze tekst nagekeken. Voor het bestuur van Stichting OpenHospi; niet voor publicatie.

**Contactpunt:** het contactpunt uit de procedure voor vorderingen, bereikbaar op <privacy@opencash.nl>. **Vervanger:** nog niet aangewezen. Iedereen in het team meldt een datalek, of een vermoeden daarvan, meteen aan <privacy@opencash.nl> (geheimhoudingsverklaring, punt 5). **Wie beslist:** twee bestuursleden van de stichting samen. Kan het niet wachten, dan beslist het contactpunt alleen; een tweede bestuurslid bevestigt dat binnen 3 werkdagen schriftelijk.

De technische stappen staan in `docs/operations/incident.md`. Deze procedure zegt wie wat beslist en wie wat te horen krijgt.

## 1. Wat een datalek is

Een inbreuk op de beveiliging waardoor persoonsgegevens per ongeluk of onrechtmatig vernietigd, verloren, gewijzigd of aan iemand verstrekt worden, of waardoor iemand er onbevoegd bij kan (AVG art. 4 punt 12). Ook een lek dat alleen kán zijn gebeurd telt, tot het tegendeel vaststaat.

Een lek kan binnenkomen als:

- een melding van de server of de uptime-controle op <ops@opencash.nl>, of een fout in Sentry;
- een melding van een subverwerker: Hetzner, Google (Cloud Data Processing Addendum 7.2) of Sentry (DPA 5.1.0, §4.2);
- een melding van een vereniging, een gebruiker of een onderzoeker (<security@opencash.nl>, `/.well-known/security.txt`);
- iets wat iemand van het team zelf ziet.

## 2. Het eerste uur

1. Het contactpunt noteert het tijdstip waarop het team het lek kende. Vanaf dat moment lopen de 24 uur van de verwerkersovereenkomst (artikel 12 lid 1) en de 72 uur van de AVG (art. 33 lid 1).
2. Het contactpunt opent een verslag in de gedeelde Google Drive-map van het bestuur (zie 6).
3. Wie de server beheert, stopt het lek en bewaart de sporen volgens `docs/operations/incident.md`. Niemand start een verwijdering voor een vereniging waar het lek over kan gaan, en niemand wist logs.

## 3. Van wie zijn de gegevens

| Gegevens | Wie is verantwoordelijk | Wat de stichting doet |
|---|---|---|
| de boekhouding, documenten, accounts, uitnodigingen en de e-mail aan gebruikers van een vereniging (verwerkersovereenkomst bijlage II) | de vereniging; de stichting is verwerker | binnen 24 uur de vereniging inlichten (4). De vereniging beslist of zij het bij de AP meldt en aan de mensen zelf vertelt (AVG art. 33 lid 2; verwerkersovereenkomst artikel 12 lid 3). |
| aanmeldingen, beveiligingslogs, foutmeldingen, e-mail over aanmeldingen en hulp (privacyverklaring) | de stichting zelf | binnen 72 uur bij de AP melden, tenzij het lek waarschijnlijk geen risico geeft (AVG art. 33 lid 1); bij een hoog risico ook de mensen zelf inlichten (art. 34 lid 1) |

Gaat een lek over beide, dan doet de stichting beide.

## 4. De vereniging inlichten, binnen 24 uur

1. Het contactpunt mailt het bestuur en het algemene adres van elke vereniging waarvan gegevens geraakt kunnen zijn. Dat gaat via de melding aan het bestuur in het admin-dashboard ([#743](https://github.com/OpenHospi/OpenCash/issues/743)); de stichting ziet daarbij geen adres. Zolang die er niet is, mailt het contactpunt vanaf <privacy@opencash.nl> het algemene adres dat de vereniging bij de aanmelding gaf (register van verwerkingen als verwerker).
2. In de mail staat, zoals artikel 12 lid 2 van de verwerkersovereenkomst en AVG art. 33 lid 3 vragen:
   - wat er gebeurd is, en wanneer;
   - om welke gegevens het gaat, en ongeveer hoeveel mensen en gegevens;
   - wat de gevolgen kunnen zijn;
   - wat de stichting gedaan heeft en nog doet, en wat de vereniging zelf kan doen;
   - het contactpunt bij de stichting.
3. Bij de mail zit een concept voor de melding bij de AP, met dezelfde punten. Gaat het om een vereniging met een religieus, politiek of vakbondsdoel, dan zegt de mail dat een account of een betaling al iets over een lid kan verraden (verwerkersovereenkomst artikel 9 lid 1), zodat de vereniging de mensen zelf waarschijnlijk moet inlichten (AVG art. 34).
4. Weet de stichting nog niet alles, dan gaat de mail toch binnen 24 uur, met wat bekend is. De rest volgt zodra het bekend is (AVG art. 33 lid 4).
5. Vraagt een vordering de stichting om te zwijgen, dan geldt eerst de procedure voor vorderingen.

## 5. Zelf melden bij de AP

Voor de gegevens waarvoor de stichting zelf verantwoordelijk is, meldt het contactpunt het lek binnen 72 uur bij de Autoriteit Persoonsgegevens via het meldloket op <https://autoriteitpersoonsgegevens.nl/>, tenzij de twee bestuursleden vastleggen waarom het lek waarschijnlijk geen risico geeft. Een latere melding noemt de reden van de vertraging (AVG art. 33 lid 1). Bij een hoog risico mailt het contactpunt ook de mensen zelf, in duidelijke taal, met de punten van art. 33 lid 3 onder b, c en d (art. 34 lid 1 en 2).

## 6. Vastleggen

Elk lek komt in het register van datalekken, ook als niemand het meldt (AVG art. 33 lid 5): de feiten, de gevolgen, wat de stichting deed, wie werd ingelicht en wanneer, en waarom wel of niet gemeld is. Het register staat in de gedeelde Google Drive-map die alleen het bestuur kan openen. Het noemt verenigingen en gebruikers met hun nummer, geen namen of e-mailadressen. Het blijft [5 jaar] na het lek bewaard.

Na elk lek kijken de twee bestuursleden binnen een maand wat er moet veranderen, en zetten dat op de tracker.

## 7. De jaarlijkse samenvatting

Elk jaar in maart stuurt de stichting alle verenigingen een korte samenvatting van de beveiliging over het vorige kalenderjaar (verwerkersovereenkomst artikel 13 lid 2), via de melding aan het bestuur ([#743](https://github.com/OpenHospi/OpenCash/issues/743)). Het contactpunt schrijft haar; een tweede bestuurslid leest haar voor ze verstuurd wordt. Erin staat:

- wat er aan de beveiliging veranderde, met de releases en de wijzigingen in bijlage III;
- hoeveel datalekken er waren en van welke soort, zonder verenigingen te noemen;
- de uitkomst van de maandelijkse test van het terugzetten van een back-up (`restore-test.service`), met elke mislukte test en wat daarna gebeurde;
- de wijzigingen in de subverwerkers (bijlage IV);
- wat er het komende jaar aan de beveiliging verandert.

Een kopie van elke samenvatting gaat in de gedeelde Drive-map van het bestuur.
