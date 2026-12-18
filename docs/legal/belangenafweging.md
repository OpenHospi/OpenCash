<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Belangenafweging OpenCash

> **Concept, nog niet vastgesteld.** Versie van 17 december 2026. Geen jurist heeft deze tekst nagekeken.

Stichting OpenHospi gebruikt voor aanmeldingen en hun controle, beveiligingslogs, foutmeldingen en e-mail over aanmeldingen en hulp het gerechtvaardigd belang als grondslag (AVG art. 6 lid 1 onder f). De accounts van gebruikers, de uitnodigingen en de e-mail aan gebruikers verwerkt de stichting in opdracht van de vereniging, volgens de verwerkersovereenkomst; de grondslag daarvoor kiest de vereniging. Die grondslag vraagt drie toetsen: is het belang gerechtvaardigd, is de verwerking nodig, en wegen de belangen van de mensen zelf niet zwaarder (AVG overweging 47). Deze pagina legt die toetsen vast. De [privacyverklaring](privacyverklaring.md) noemt per verwerking de gegevens en de bewaartermijn.

## Waarom geen andere grondslag

- **Een overeenkomst met de persoon (art. 6 lid 1 onder b)** past niet. De stichting sluit de overeenkomst over OpenCash met de vereniging. Een lid, penningmeester of bestuurslid is daar geen partij bij.
- **Toestemming (art. 6 lid 1 onder a)** past niet. Zonder controle van de aanmelding kan een vereniging OpenCash niet gebruiken, dus de toestemming is niet vrij gegeven (art. 4 punt 11). En een beveiligingslog moet blijven, ook als iemand de toestemming intrekt.

## 1. Het belang

De stichting wil:

1. OpenCash alleen aan echte Nederlandse verenigingen geven en voorkomen dat iemand een vereniging claimt die niet de zijne is;
2. voorkomen dat iemand OpenCash gebruikt om spam of phishing te sturen vanaf het domein van OpenCash;
3. OpenCash beveiligen tegen inbraak en misbruik, en fouten vinden en oplossen;
4. berichten over een aanmelding sturen en vragen beantwoorden.

Deze belangen zijn echt en nu aanwezig: zonder deze verwerkingen werkt OpenCash niet, of niet veilig. Netwerk- en informatiebeveiliging en het voorkomen van fraude noemt de AVG zelf als gerechtvaardigd belang (overweging 47 en 49). De vereniging heeft er hetzelfde belang bij: haar boekhouding moet afgeschermd zijn.

## 2. Nodig, en niet meer dan nodig

- Een aanmelding kan niet zonder naam en e-mailadres: de controle moet weten wie de vereniging aanmeldt en hoe het team die persoon bereikt.
- De controle van een aanmelding vraagt geen geboortedatum, kopie van een identiteitsbewijs of uittreksel. Zij gebruikt het openbare handelsregister in plaats van extra gegevens van de persoon.
- Namen in de controle verdwijnen 30 dagen na de definitieve beslissing. Daarna blijft alleen "gecontroleerd" met de datum.
- De tellers van inlogpogingen bestaan 1 minuut en bevatten een hash van de sessie, nooit de sessie zelf.
- Foutmeldingen en metingen bevatten geen persoonsgegevens: een test houdt namen, e-mailadressen en paden met gegevens eruit.
- Een lichtere weg met hetzelfde resultaat is er niet. Een aanmelding zonder controle opent de deur voor misbruik. Een controle zonder namen kan niet nagaan of iemand de vereniging mag vertegenwoordigen.

## 3. De afweging

**Wat mensen mogen verwachten.** Wie een vereniging aanmeldt, verwacht dat de dienst naam en e-mailadres gebruikt om de aanmelding te controleren, en wie inlogt, dat inlogpogingen beveiligd worden. Niemand hoeft te verwachten dat de stichting de gegevens voor iets anders gebruikt, en dat doet zij ook niet: geen reclame, geen verkoop, geen profielen.

**De gevolgen voor mensen.** De gegevens zijn contactgegevens en technische gegevens. De stichting vraagt niet naar bijzondere gegevens (art. 9) of strafrechtelijke gegevens (art. 10). Bij een vereniging met een religieus, politiek of vakbondsdoel kan een aanmelding wel laten zien dat iemand daar bestuurslid is; de controle gebruikt dat nergens voor, en na een afwijzing verdwijnen naam en e-mailadres 30 dagen na de definitieve beslissing. Accounts en uitnodigingen verwerkt de stichting voor de vereniging, die zelf de grond van art. 9 lid 2 draagt (verwerkersovereenkomst artikel 9). Niemand wordt beoordeeld door een computer: een aanmelding wordt nooit vanzelf afgewezen (art. 22). Een afwijzing raakt de vereniging, niet de persoon. Wel kan een lek van naam en e-mailadres leiden tot phishing; daarom staan ze versleuteld.

**De waarborgen.**

- Naam en e-mailadres staan versleuteld met de sleutel van de vereniging. Het beheerscherm van OpenCash ziet alleen metadata.
- Het controleteam tekende een geheimhoudingsverklaring en beoordeelt geen vereniging waar het zelf lid van is.
- Ieder kan bezwaar maken (art. 21). De privacyverklaring zegt dat apart en duidelijk, al bij het aanmeldformulier (art. 21 lid 4).
- De bewaartermijnen zijn kort en vast.

**De uitkomst.** De belangen van de stichting en de vereniging wegen zwaarder dan de inbreuk op de privacy van de mensen om wie het gaat, mits de waarborgen hierboven gelden. Verandert een verwerking, dan maakt de stichting deze afweging opnieuw.

| | |
|---|---|
| Vastgesteld door | Ruben Talstra, voorzitter |
| Datum | nog niet vastgesteld |
| Opnieuw bekijken | elk jaar |
