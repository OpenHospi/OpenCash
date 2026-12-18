<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Register van verwerkingen: Stichting OpenHospi als verwerkingsverantwoordelijke

> **Concept, nog niet vastgesteld.** Versie van 17 december 2026. Geen jurist heeft deze tekst nagekeken. Voor het bestuur van Stichting OpenHospi; de stichting geeft het register aan de Autoriteit Persoonsgegevens als die erom vraagt (AVG art. 30 lid 4).

Dit is het register van de verwerkingen waarvoor de stichting zelf verantwoordelijk is (AVG art. 30 lid 1). De boekhouding van een vereniging hoort hier niet bij: daarvoor werkt de stichting als verwerker, en die verwerkingen staan in het [register als verwerker](register-verwerker.md).

De uitzondering van art. 30 lid 5 voor organisaties met minder dan 250 mensen in dienst geldt niet, want OpenCash verwerkt deze gegevens doorlopend en niet incidenteel.

De gegevens hieronder komen uit de [privacyverklaring](privacyverklaring.md), de [belangenafweging](belangenafweging.md), de [geheimhoudingsverklaring](geheimhoudingsverklaring.md) en de [procedure voor vorderingen](procedure-vorderingen.md). Verandert een van die teksten, dan verandert dit register mee.

## 1. De verwerkingsverantwoordelijke (lid 1 onder a)

| | |
|---|---|
| Naam | Stichting OpenHospi |
| Plaats | Groningen. Het volledige adres staat in het handelsregister onder KvK-nummer 42025113. |
| KvK-nummer | 42025113 |
| Contact over privacy | <privacy@opencash.nl> |
| Namens de stichting | Ruben Talstra, voorzitter |
| Gezamenlijke verwerkingsverantwoordelijken | geen (verwerkersovereenkomst artikel 1 lid 3) |
| Vertegenwoordiger (art. 27) | niet nodig: de stichting is in de Europese Unie gevestigd (art. 27 lid 1) |
| Functionaris gegevensbescherming | geen |

## 2. De verwerkingen (lid 1 onder b, c, d en f)

Voor de verwerkingen 2.1 tot en met 2.7 is de grondslag het gerechtvaardigd belang van de stichting (AVG art. 6 lid 1 onder f); de afweging staat in de belangenafweging. Voor 2.8 en 2.9 is de grondslag een wettelijke plicht (art. 6 lid 1 onder c): voor 2.8 art. 28 lid 3 onder b, voor 2.9 de wet die de vordering noemt. De ontvangers die in elke verwerking terugkomen, staan in hoofdstuk 3.

### 2.1 Aanmelden van een vereniging

- **Doel:** OpenCash alleen aan echte verenigingen geven, en voorkomen dat iemand OpenCash gebruikt voor spam of phishing, of een vereniging claimt die niet de zijne is.
- **Betrokkenen:** wie een vereniging aanmeldt.
- **Gegevens:** naam, e-mailadres en rol in het bestuur; naam, KvK-nummer en plaats van de vereniging; hoe iemand inlogt en bij welke uitgever; het domein van het e-mailadres; het IP-adres voor de limiet op aanmeldingen. Zonder KvK-inschrijving: een korte omschrijving en één openbare link.
- **Ontvangers:** het controleteam van de stichting; Hetzner en Google Workspace (hoofdstuk 3).
- **Wissen:** afgewezen: naam en e-mailadres 30 dagen na de definitieve beslissing, de beslissing na 12 maanden. Goedgekeurd: zolang de vereniging OpenCash gebruikt; daarna verdwijnen de gegevens met haar administratie (verwerkersovereenkomst artikel 15 en 16).

### 2.2 Een tweede aanmelding met hetzelfde KvK-nummer

- **Doel:** nagaan wie de vereniging echt vertegenwoordigt.
- **Betrokkenen:** wie de tweede aanmelding doet.
- **Gegevens:** de naam van de aanvrager, naast de gegevens van 2.1.
- **Ontvangers:** het controleteam van de stichting; Hetzner (hoofdstuk 3).
- **Wissen:** 30 dagen na de definitieve beslissing.

### 2.3 Accepteren van de verwerkersovereenkomst

- **Doel:** weten dat wie de verwerkersovereenkomst accepteert, dat namens de vereniging mag.
- **Betrokkenen:** de bestuursleden die accepteren; de bestuurders die het openbare handelsregister noemt.
- **Gegevens:** naam, functie en of iemand de vereniging alleen of samen met anderen mag vertegenwoordigen; de namen van de bestuurders uit het handelsregister, één keer vergeleken.
- **Ontvangers:** het controleteam van de stichting; Hetzner en Google Workspace, voor de bevestigingsmail (hoofdstuk 3).
- **Wissen:** 30 dagen na de definitieve beslissing; daarna blijft alleen "gecontroleerd" met de datum.

### 2.4 Accounts en inloggen

- **Doel:** de mensen die een vereniging kiest toegang geven tot haar boekhouding, en iedereen anders buiten houden.
- **Betrokkenen:** iedereen met een account bij OpenCash, en wie een bestuurslid uitnodigt.
- **Gegevens:** naam, e-mailadres, taal, vereniging en rol; passkeys (de publieke sleutel en de naam die de gebruiker eraan geeft); herstelcodes, alleen als hash; sessies: IP-adres, browser en laatste activiteit, met een sessiecookie en een cookie tegen misbruik van formulieren vanaf andere sites. Bij inloggen via de vereniging: een kenmerk van het account daar, het e-mailadres, de naam en hoe iemand daar inlogde.
- **Herkomst:** van de persoon zelf; van het bestuurslid dat uitnodigt (naam en e-mailadres); van het inlogsysteem van de vereniging, zoals Congressus, Microsoft of Google.
- **Ontvangers:** de bestuursleden en de penningmeester van de vereniging zien naam, e-mailadres en rol; het inlogsysteem van de vereniging weet dat iemand bij OpenCash inlogde; Hetzner en Google Workspace (hoofdstuk 3).
- **Wissen:** zolang het account bestaat. Vertrekt de vereniging, dan verdwijnt het account met haar administratie. Een gesloten account: 30 dagen na het sluiten.

### 2.5 Beveiligingslogs

- **Doel:** OpenCash en de boekhoudingen beveiligen tegen inbraak en misbruik (AVG overweging 49).
- **Betrokkenen:** bezoekers en gebruikers van OpenCash; het controleteam van de stichting.
- **Gegevens:** het aantal inlogpogingen per IP-adres en per browser; het aantal aanmeldingen per IP-adres; de logs van de webserver (IP-adres, tijd, opgevraagde pagina en verwijzende pagina zonder wat na het vraagteken staat, statuscode en browser); de overige logs van de servers; het logboek van de sleutelserver, waarin waarden onleesbaar gemaakt zijn; het logboek van de beslissingen van het controleteam, met alleen kenmerken.
- **Ontvangers:** Hetzner (hoofdstuk 3).
- **Wissen:** de tellers van inlogpogingen na 1 minuut, de tellers van aanmeldingen per IP-adres na 24 uur, de logs van de webserver na 14 dagen; de rest na 1 jaar.

### 2.6 Foutmeldingen en metingen

- **Doel:** fouten vinden en oplossen.
- **Betrokkenen:** gebruikers van OpenCash. Foutmeldingen en metingen horen geen persoonsgegevens te bevatten; het register noemt ze voor de zekerheid.
- **Gegevens:** bij een fout het soort fout, de statuscode en de plek in de code; bij een meting van een verzoek de route, zoals `/v/{slug}`, de statuscode en de duur. Geen namen, e-mailadressen, IP-adressen van gebruikers, bedragen of inhoud van verzoeken.
- **Ontvangers:** Sentry (hoofdstuk 3).
- **Wissen:** na 90 dagen.

### 2.7 E-mail en hulp

- **Doel:** mensen uitnodigen, berichten over hun vereniging sturen, en vragen beantwoorden.
- **Betrokkenen:** gebruikers van OpenCash, wie uitgenodigd wordt, en iedereen die <support@opencash.nl> mailt.
- **Gegevens:** naam, e-mailadres en de tekst van berichten die de stichting stuurt of ontvangt.
- **Ontvangers:** Google Workspace en Hetzner (hoofdstuk 3).
- **Wissen:** berichten aan en van support 2 jaar na het laatste bericht; het logboek van verzonden e-mail na 90 dagen.

### 2.8 Geheimhoudingsverklaringen van het team

- **Doel:** vastleggen dat iedereen die voor OpenCash bij gegevens van verenigingen of gebruikers kan, geheimhouding beloofde voordat die persoon toegang kreeg (AVG art. 28 lid 3 onder b).
- **Betrokkenen:** de vrijwilligers van het OpenCash-team.
- **Gegevens:** naam, taak in het team, datum en plaats, handtekening.
- **Ontvangers:** het bestuur van de stichting.
- **Wissen:** zolang de persoon toegang heeft, en daarna nog 5 jaar (BW 3:310 lid 1).

### 2.9 Vorderingen van politie, justitie of een andere instantie

- **Doel:** een vordering controleren, alleen geven wat zij afdwingt, en vastleggen wat de stichting gaf.
- **Betrokkenen:** de personen om wie een vordering gaat, en wie de vordering doet.
- **Gegevens:** de vordering, wat de stichting gaf, en elk bevel om te bewaren met zijn einddatum; bij een mondelinge vordering wie belde en wanneer.
- **Ontvangers:** de instantie die de vordering doet, alleen wat de vordering afdwingt; Google Workspace, want de stukken staan in een gedeelde Google Drive-map die alleen het bestuur kan openen.
- **Wissen:** na 7 jaar.

## 3. Ontvangers (lid 1 onder d)

De stichting verkoopt geen gegevens en gebruikt ze niet voor reclame. Deze bedrijven verwerken gegevens in opdracht van de stichting:

| Bedrijf | Waarvoor | Waar |
|---|---|---|
| Hetzner Online GmbH | servers, database, sleutels en back-ups | Duitsland |
| Google Cloud EMEA Limited (Google Workspace) | e-mail van OpenCash; de Google Drive-map van het bestuur | Google kiest de plek, ook buiten de Europese Economische Ruimte (EER) |
| Functional Software, Inc. (Sentry) | foutmeldingen en metingen, zonder persoonsgegevens | opslag in Frankfurt, Duitsland; Sentry is een Amerikaans bedrijf |

De accounts bij deze drie bedrijven staan op naam van de stichting, en de stichting sloot met elk een verwerkersovereenkomst.

Verder krijgen gegevens:

- de bestuursleden en de penningmeester van de vereniging van een gebruiker (2.4);
- het inlogsysteem van de vereniging, als iemand daarmee inlogt (2.4);
- politie, justitie of een andere instantie, alleen als de wet de stichting verplicht, en nooit meer dan gevraagd mag worden (2.9).

## 4. Doorgifte buiten de EER (lid 1 onder e)

| Ontvanger | Land | Waarborg |
|---|---|---|
| Google Cloud EMEA Limited (Google Workspace) | Verenigde Staten, en andere landen die Google kiest | adequaatheidsbesluit voor het EU-US Data Privacy Framework (Uitvoeringsbesluit (EU) 2023/1795), waarbij Google aangesloten is; voor een land zonder adequaatheidsbesluit de standaardbepalingen van Uitvoeringsbesluit (EU) 2021/914 |
| Functional Software, Inc. (Sentry) | Verenigde Staten, omdat Sentry een Amerikaans bedrijf is; de opslag is in Frankfurt | adequaatheidsbesluit voor het EU-US Data Privacy Framework (Uitvoeringsbesluit (EU) 2023/1795), waarbij Sentry aangesloten is; vervalt dat, dan de standaardbepalingen van Uitvoeringsbesluit (EU) 2021/914 |

De stichting doet geen doorgifte op grond van art. 49 lid 1, tweede alinea.

## 5. Beveiliging (lid 1 onder g)

- **Versleuteling.** Naam en e-mailadres staan versleuteld met de sleutel van de vereniging (AES-256-GCM). De sleutels staan in een aparte sleuteldienst bij Hetzner.
- **Inloggen.** OpenCash heeft geen wachtwoorden: iemand logt in met een passkey of via het inlogsysteem van de vereniging. Van een passkey bewaart OpenCash alleen de publieke sleutel, van een herstelcode alleen een hash.
- **Scheiding.** Het beheerscherm van OpenCash heeft een eigen rol en een eigen databasegebruiker en ziet alleen metadata. Het team heeft geen toegang tot de boekhouding van een vereniging, ook niet om te helpen.
- **Verbindingen.** Het verkeer naar OpenCash is versleuteld met TLS 1.3, en ook de verbinding tussen de servers en de database is versleuteld.
- **Back-ups.** Versleuteld, op de server in Falkenstein en in een aparte opslag in Neurenberg. Gewiste gegevens zijn binnen 35 dagen ook uit de back-ups verdwenen.
- **Zuinige logs.** De tellers van inlogpogingen bestaan 1 minuut en bevatten een hash van de sessie, nooit de sessie zelf. Het logboek van de sleutelserver maakt waarden onleesbaar. Foutmeldingen en metingen bevatten geen persoonsgegevens; een test controleert dat.
- **Mensen.** Iedereen in het team tekent de geheimhoudingsverklaring voordat die persoon toegang krijgt. Het controleteam beoordeelt geen vereniging waar het zelf lid van is.

Meer staat in bijlage III van de verwerkersovereenkomst.

| | |
|---|---|
| Vastgesteld door | Ruben Talstra, voorzitter |
| Datum | nog niet vastgesteld |
