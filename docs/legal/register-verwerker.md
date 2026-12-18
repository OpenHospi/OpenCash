<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Register van verwerkingen: Stichting OpenHospi als verwerker

> **Concept, nog niet vastgesteld.** Versie van 17 december 2026. Geen jurist heeft deze tekst nagekeken. Voor het bestuur van Stichting OpenHospi; de stichting geeft het register aan de Autoriteit Persoonsgegevens als die erom vraagt (AVG art. 30 lid 4).

Dit is het register van de verwerkingen die de stichting met OpenCash voor verenigingen doet (AVG art. 30 lid 2). Elke vereniging is verwerkingsverantwoordelijke voor haar eigen boekhouding, en de [verwerkersovereenkomst](verwerkersovereenkomst.md) is haar opdracht aan de stichting. Wat de stichting zelf bepaalt, zoals de controle van aanmeldingen en beveiligingslogs, staat in het [register als verwerkingsverantwoordelijke](register-verantwoordelijke.md).

De uitzondering van art. 30 lid 5 voor organisaties met minder dan 250 mensen in dienst geldt niet, want OpenCash verwerkt deze gegevens doorlopend en niet incidenteel.

De gegevens hieronder komen uit de bijlagen van de verwerkersovereenkomst. Verandert die overeenkomst, dan verandert dit register mee.

## 1. De verwerker (lid 2 onder a)

| | |
|---|---|
| Naam | Stichting OpenHospi |
| Plaats | Groningen. Het volledige adres staat in het handelsregister onder KvK-nummer 42025113. |
| KvK-nummer | 42025113 |
| Contact over privacy en datalekken | <privacy@opencash.nl> |
| Namens de stichting | Ruben Talstra, voorzitter |
| Vertegenwoordiger (art. 27) | niet nodig: de stichting is in de Europese Unie gevestigd (art. 27 lid 1) |
| Functionaris gegevensbescherming | geen |

## 2. De verenigingen voor wie de stichting werkt (lid 2 onder a)

Elke vereniging die de verwerkersovereenkomst accepteerde, is een verwerkingsverantwoordelijke in dit register. De lijst van verenigingen komt uit de metadata van het beheerscherm van OpenCash, die het team kan lezen zonder de sleutel van een vereniging. Per vereniging staat daar wat bijlage I van de verwerkersovereenkomst vastlegt:

- de naam van de vereniging;
- het KvK-nummer, of "geen";
- het algemene e-mailadres dat de vereniging bij de aanmelding gaf, het contact over privacy en datalekken;
- de functionaris gegevensbescherming van de vereniging, als zij die in bijlage I invulde;
- dat bestuursleden accepteerden zoals artikel 2 vraagt, met de datum waarop de stichting dat met het handelsregister vergeleek.

Het e-mailadres van een rol binnen de vereniging staat versleuteld met haar sleutel. Dit register heeft het niet nodig, en de stichting leest het er nooit voor.

Een vertegenwoordiger in de zin van art. 27 heeft geen vereniging nodig: OpenCash is alleen voor verenigingen die in Nederland gevestigd zijn (verwerkersovereenkomst artikel 1 lid 4).

## 3. De verwerkingen voor elke vereniging (lid 2 onder b)

Voor elke vereniging doet de stichting dezelfde verwerkingen, zoals bijlage II van de verwerkersovereenkomst ze beschrijft.

- **Doel:** de boekhouding van de vereniging bijhouden. Daar horen declaraties, betalingen, het budget per kostenplaats, de controle door de kascommissie, de cijfers voor btw, vennootschapsbelasting en jaarrekening, en de export bij. Ook de accounts waarmee haar gebruikers inloggen, en de uitnodigingen en berichten aan hen.
- **Handelingen:** opslaan, ordenen, bankregels bij boekingen zoeken, tonen aan wie de vereniging toegang geeft, mensen uitnodigen, overzichten en exports maken, berichten mailen en verwijderen.
- **Betrokkenen:** leden en oud-leden, bestuursleden en commissieleden, vrijwilligers, donateurs, en mensen die iets aan de vereniging leveren, betalen of van haar krijgen.
- **Gegevens:**
  - naam, e-mailadres, adres en lidnummer;
  - rekeningnummer en naam van de rekeninghouder;
  - wat iemand betaalde, kreeg of declareerde, met datum en omschrijving;
  - bankafschriften, bonnen, facturen en andere documenten, met alles wat daarop staat;
  - vergoedingen aan vrijwilligers en andere betalingen aan personen;
  - de rol van gebruikers en wie wanneer wat deed in de boekhouding;
  - van gebruikers: taal, passkeys, herstelcodes als hash, sessies met IP-adres en browser, en bij inloggen via het inlogsysteem van de vereniging een kenmerk van het account daar;
  - een geboortedatum, alleen als de Belastingdienst die van de vereniging vraagt voor een betaling aan iemand.
- **Bijzondere gegevens:** OpenCash vraagt er niet om, maar ze kunnen op een document staan. Bij een vereniging met een religieus, politiek of vakbondsdoel verraadt al een account, een uitnodiging of een contributiebetaling iets over een lid. De vereniging beslist of zij ze verwerkt en draagt zelf de grond van AVG art. 9 lid 2 (verwerkersovereenkomst artikel 9).
- **Bewaren en wissen:** volgens het bewaarschema in bijlage II van de verwerkersovereenkomst. Een boekjaar met zijn documenten blijft 7 jaar na het einde van het boekjaar en daarna nog 1 jaar alleen als export. Vertrekt een vereniging, dan wist de stichting alles 30 dagen na de einddatum (artikel 15 en 16); bestaat zij niet meer, 90 dagen na de vereffening (artikel 17). Back-ups blijven hoogstens 35 dagen.

## 4. Subverwerkers

| Bedrijf | Waarvoor | Waar |
|---|---|---|
| Hetzner Online GmbH, Industriestraße 25, 91710 Gunzenhausen, Duitsland | servers, database, sleutels, documenten en back-ups | Duitsland (Falkenstein en Neurenberg) |
| Google Cloud EMEA Limited, 70 Sir John Rogerson's Quay, Dublin 2, Ierland (Google Workspace) | e-mail van OpenCash: namen, e-mailadressen en de tekst van berichten, met daarin soms de omschrijving en het bedrag van bijvoorbeeld een declaratie. Het logboek van verzonden e-mail blijft 90 dagen; daarna verwijdert Google het binnen 180 dagen. | Google kiest zelf de plek, ook buiten Europa |
| Functional Software, Inc. (Sentry), 45 Fremont Street, San Francisco, Verenigde Staten | foutmeldingen en metingen: alleen het soort fout, de statuscode en de plek in de code, of de route en de duur van een verzoek; geen namen, e-mailadressen, bedragen of boekingen. Het register noemt Sentry voor de zekerheid. Foutmeldingen blijven 90 dagen. | opslag in Frankfurt, Duitsland |

Mollie, Congressus en de bank van een vereniging zijn geen subverwerkers: met hen heeft de vereniging zelf een overeenkomst.

## 5. Doorgifte buiten de EER (lid 2 onder c)

De boekhouding, de documenten en de back-ups staan in de Europese Unie (verwerkersovereenkomst artikel 10 lid 6). Alleen e-mail en foutmeldingen kunnen erbuiten terechtkomen:

| Subverwerker | Land | Waarborg |
|---|---|---|
| Google Cloud EMEA Limited (Google Workspace) | Verenigde Staten, en andere landen die Google kiest | adequaatheidsbesluit voor het EU-US Data Privacy Framework (Uitvoeringsbesluit (EU) 2023/1795), waarbij Google aangesloten is; waar dat niet geldt, de standaardbepalingen van Uitvoeringsbesluit (EU) 2021/914 |
| Functional Software, Inc. (Sentry) | mogelijk de Verenigde Staten, omdat Sentry een Amerikaans bedrijf is | adequaatheidsbesluit voor het EU-US Data Privacy Framework (Uitvoeringsbesluit (EU) 2023/1795), waarbij Sentry aangesloten is; vervalt dat, dan de standaardbepalingen van Uitvoeringsbesluit (EU) 2021/914 |

De stichting doet geen doorgifte op grond van art. 49 lid 1, tweede alinea.

## 6. Beveiliging (lid 2 onder d)

Bijlage III van de verwerkersovereenkomst beschrijft de maatregelen in detail. In het kort:

- **Versleutelen.** Elke vereniging heeft een eigen sleutel (AES-256-GCM). Daarmee zijn omschrijvingen, namen, rekeningnummers, andere gegevens over personen, documenten en de wachtwoorden van koppelingen versleuteld. De sleutels staan in een aparte sleuteldienst die alleen de software van OpenCash mag gebruiken.
- **Scheiden.** De database laat een vereniging alleen haar eigen gegevens zien. Het beheerscherm van OpenCash heeft geen toegang tot boekhoudingen, documenten of sleutels, en het team heeft in de software geen toegang tot een boekhouding.
- **Inloggen.** OpenCash heeft geen wachtwoorden. Wie de hele boekhouding ziet, gebruikt altijd een passkey of een beveiligingssleutel.
- **Verbindingen.** TLS 1.3 tussen de gebruiker en OpenCash; ook de verbinding tussen de servers en de database is versleuteld.
- **Vastleggen.** Een logboek houdt bij wie wat wijzigde; achteraf iets in dat logboek veranderen valt op.
- **Back-ups.** Versleuteld, op de server in Falkenstein en in een aparte opslag in Neurenberg. Elke maand test de stichting of terugzetten lukt.
- **Mensen.** Iedereen in het team tekent de geheimhoudingsverklaring voordat die persoon toegang krijgt.

De grenzen van deze maatregelen staan ook in bijlage III: bedragen, datums en nummers zijn niet met de sleutel van de vereniging versleuteld, en de ene beheerder van de sleutelserver kan technisch bij de sleutels.

| | |
|---|---|
| Vastgesteld door | Ruben Talstra, voorzitter |
| Datum | nog niet vastgesteld |
