<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Register van verwerkingen: Stichting OpenHospi als verwerkingsverantwoordelijke

> **Concept, nog niet vastgesteld.** Versie van 21 december 2026. Geen jurist heeft deze tekst nagekeken. Voor het bestuur van Stichting OpenHospi; de stichting geeft het register aan de Autoriteit Persoonsgegevens als die erom vraagt (AVG art. 30 lid 4).

Dit is het register van de verwerkingen waarvoor de stichting zelf verantwoordelijk is (AVG art. 30 lid 1). De boekhouding van een vereniging hoort hier niet bij, en ook niet de accounts van haar gebruikers, de uitnodigingen en de e-mail aan hen: daarvoor werkt de stichting als verwerker, en die verwerkingen staan in het [register als verwerker](register-verwerker.md).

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

Voor de verwerkingen 2.1 tot en met 2.6 is de grondslag het gerechtvaardigd belang van de stichting (AVG art. 6 lid 1 onder f); de afweging staat in de belangenafweging. Voor 2.7 en 2.8 is de grondslag een wettelijke plicht (art. 6 lid 1 onder c): voor 2.7 art. 28 lid 3 onder b, voor 2.8 de wet die de vordering noemt. De ontvangers die in elke verwerking terugkomen, staan in hoofdstuk 3.

### 2.1 Aanmelden van een vereniging

- **Doel:** OpenCash alleen aan echte verenigingen geven, en voorkomen dat iemand OpenCash gebruikt voor spam of phishing, of een vereniging claimt die niet de zijne is.
- **Betrokkenen:** wie een vereniging aanmeldt.
- **Gegevens:** naam, e-mailadres en rol in het bestuur; naam, KvK-nummer en plaats van de vereniging en haar algemene e-mailadres; hoe iemand inlogt en bij welke uitgever; het domein van het e-mailadres; het IP-adres voor de limiet op aanmeldingen. Zonder KvK-inschrijving: een korte omschrijving en één openbare link. Vrijwillig: de uitslag van een getekend KvK-uittreksel, zonder het bestand en zonder namen of geboortedata van bestuurders.
- **Ontvangers:** het controleteam van de stichting, met naam en e-mailadres van wie aanmeldt en het algemene e-mailadres van de vereniging, om de aanmelding te beoordelen en contact op te nemen; Hetzner en Google Workspace (hoofdstuk 3).
- **Wissen:** afgewezen: de administratie met naam en e-mailadres 30 dagen na de definitieve beslissing, of later als er dan nog een bezwaar of een bewaarbevel loopt; de reden en de toelichting van de afwijzing na hoogstens 12 maanden. Goedgekeurd: zolang de vereniging OpenCash gebruikt; daarna verdwijnen de gegevens met haar administratie (verwerkersovereenkomst artikel 15 tot en met 17). Naam en e-mailadres van wie aanmeldde en het algemene e-mailadres van de vereniging voor het controleteam wist OpenCash 30 dagen na de beslissing over de aanmelding, goedgekeurd of afgewezen.

### 2.2 Accepteren van de verwerkersovereenkomst en de gebruiksvoorwaarden

- **Doel:** kunnen laten zien wie de teksten namens de vereniging accepteerde.
- **Betrokkenen:** het bestuurslid dat accepteert.
- **Gegevens:** wie accepteerde, de functie en de verklaring bevoegd te zijn; de versie en de SHA-256 van elke tekst en het tijdstip. Het team vergelijkt dat niet met het handelsregister.
- **Ontvangers:** Hetzner en Google Workspace, voor de bevestigingsmail (hoofdstuk 3).
- **Wissen:** zolang de vereniging OpenCash gebruikt; daarna verdwijnt het met haar administratie.

### 2.3 Overname door een nieuw bestuur

- **Doel:** een administratie alleen aan het echte nieuwe bestuur geven, als geen rolhouder meer over is of antwoordt.
- **Betrokkenen:** wie een overname aanvraagt.
- **Gegevens:** naam, e-mailadres en plaats in het bestuur; het KvK-nummer; van het KvK-uittreksel de tijd van het zegel, de SHA-256 van het bestand en of het de aanvrager als bestuurder noemt; het IP-adres voor de limiet op uploads.
- **Ontvangers:** de huidige rolhouders en het algemene e-mailadres van de vereniging, die de naam krijgen om bezwaar te kunnen maken; het bestuur van de stichting, zonder naam en e-mailadres; Hetzner en Google Workspace (hoofdstuk 3).
- **Wissen:** naam en e-mailadres zodra de aanvraag eindigt (bezwaar, afwijzing of uitnodiging); de rest met de administratie van de vereniging.

### 2.4 Beveiligingslogs

- **Doel:** OpenCash en de boekhoudingen beveiligen tegen inbraak en misbruik (AVG overweging 49).
- **Betrokkenen:** bezoekers en gebruikers van OpenCash; het controleteam van de stichting.
- **Gegevens:** het aantal inlogpogingen per IP-adres en per browser; het aantal aanmeldingen, codes en uploads per IP-adres; de logs van de webserver (IP-adres, tijd, opgevraagde pagina en verwijzende pagina zonder wat na het vraagteken staat, statuscode en browser); de overige logs van de servers; het logboek van de sleutelserver, waarin waarden onleesbaar gemaakt zijn; het logboek van de beslissingen van het controleteam, met alleen nummers.
- **Ontvangers:** Hetzner (hoofdstuk 3).
- **Wissen:** de tellers van inlogpogingen na 1 minuut, van codes na 1 uur, van aanmeldingen en uploads per IP-adres na 24 uur; de logs van de webserver na 14 dagen; het logboek van de sleutelserver na 90 dagen; de overige logs van de servers na hoogstens 1 jaar. Het logboek van beslissingen is een hash-keten die alleen aangevuld wordt; het bevat alleen nummers en blijft.

### 2.5 Foutmeldingen en metingen

- **Doel:** fouten vinden en oplossen.
- **Betrokkenen:** gebruikers van OpenCash. Foutmeldingen en metingen horen geen persoonsgegevens te bevatten; het register noemt ze voor de zekerheid.
- **Gegevens:** bij een fout het soort fout, de statuscode en de plek in de code; bij een meting van een verzoek de route, zoals `/declaraties/{declaratie}`, de statuscode en de duur. Geen namen, e-mailadressen, IP-adressen van gebruikers, bedragen of inhoud van verzoeken.
- **Ontvangers:** Sentry (hoofdstuk 3).
- **Wissen:** na 90 dagen.

### 2.6 E-mail over aanmeldingen en hulp

- **Doel:** een aanmelding afhandelen en vragen beantwoorden. Uitnodigingen en berichten aan gebruikers stuurt de stichting voor de vereniging, als verwerker.
- **Betrokkenen:** wie een vereniging aanmeldt, en iedereen die <support@opencash.nl> mailt.
- **Gegevens:** naam, e-mailadres en de tekst van berichten over een aanmelding die de stichting stuurt, en van berichten aan en van support.
- **Ontvangers:** Google Workspace en Hetzner (hoofdstuk 3).
- **Wissen:** berichten aan en van support 2 jaar na het laatste bericht; het logboek van verzonden e-mail na 90 dagen.

### 2.7 Geheimhoudingsverklaringen van het team

- **Doel:** vastleggen dat iedereen die voor OpenCash bij gegevens van verenigingen of gebruikers kan, geheimhouding beloofde voordat die persoon toegang kreeg (AVG art. 28 lid 3 onder b).
- **Betrokkenen:** de vrijwilligers van het OpenCash-team.
- **Gegevens:** naam, taak in het team, datum en plaats, handtekening.
- **Ontvangers:** het bestuur van de stichting.
- **Wissen:** zolang de persoon toegang heeft, en daarna nog 5 jaar (BW 3:310 lid 1).

### 2.8 Vorderingen van politie, justitie of een andere instantie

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

Verder krijgen politie, justitie of een andere instantie gegevens, alleen als de wet de stichting verplicht, en nooit meer dan gevraagd mag worden (2.8).

## 4. Doorgifte buiten de EER (lid 1 onder e)

| Ontvanger | Land | Waarborg |
|---|---|---|
| Google Cloud EMEA Limited (Google Workspace) | Verenigde Staten, en andere landen die Google kiest | adequaatheidsbesluit voor het EU-US Data Privacy Framework (Uitvoeringsbesluit (EU) 2023/1795), waarbij Google aangesloten is; voor een land zonder adequaatheidsbesluit de standaardbepalingen van Uitvoeringsbesluit (EU) 2021/914 |
| Functional Software, Inc. (Sentry) | Verenigde Staten, omdat Sentry een Amerikaans bedrijf is; de opslag is in Frankfurt | adequaatheidsbesluit voor het EU-US Data Privacy Framework (Uitvoeringsbesluit (EU) 2023/1795), waarbij Sentry aangesloten is; vervalt dat, dan de standaardbepalingen van Uitvoeringsbesluit (EU) 2021/914 |

De stichting doet geen doorgifte op grond van art. 49 lid 1, tweede alinea.

## 5. Beveiliging (lid 1 onder g)

- **Versleuteling.** Naam en e-mailadres staan versleuteld met de sleutel van de vereniging (AES-256-GCM); die van wie aanmeldt staan voor het controleteam ook versleuteld met een aparte sleutel van de stichting. De sleutels staan in een aparte sleuteldienst bij Hetzner.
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
