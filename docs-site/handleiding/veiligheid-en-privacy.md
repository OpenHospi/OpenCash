<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Veiligheid en privacy

In gewone woorden: wat OpenCash doet om de boekhouding van je vereniging veilig te houden, en wat jullie zelf regelen.

## Wie wat ziet

- Alleen mensen die jullie uitnodigen of toelaten, komen in jullie administratie. Wat iemand ziet, hangt af van de [rol](./gebruikers-en-rollen.md).
- Het OpenCash-team ziet alleen gegevens over jullie account, zoals de naam van de vereniging, de status en het aantal boekingen. Het team kan jullie boekhouding niet lezen, ook niet voor hulp. Heb je hulp nodig, deel dan zelf je scherm.
- Elke wijziging van rollen en elke boeking komt in een logboek dat niemand kan aanpassen.

## Inloggen

- Er zijn geen wachtwoorden. Je logt in met een passkey of via de inlog van je vereniging.
- Logt iemand in vanuit een nieuwe browser, dan krijgt diegene een e-mail.
- Een rol met toegang tot de boekhouding vraagt altijd een tweede stap: een passkey, of de inlog van je vereniging met tweestapsverificatie.

## Versleuteling en opslag

- OpenCash draait op servers van Hetzner in Duitsland. De back-ups staan versleuteld op een tweede plek van Hetzner in Duitsland.
- Elke vereniging heeft een eigen sleutel. Namen, IBAN's, omschrijvingen, documenten en bankbestanden staan daarmee versleuteld (AES-256). Bedragen staan onversleuteld, zodat de database kan controleren dat elke boeking in balans is.
- Het verkeer tussen je browser en OpenCash is versleuteld met TLS 1.3, ook bestand tegen toekomstige quantumcomputers.
- Elk geüpload bestand wordt op malware gecontroleerd.
- Foutmeldingen gaan naar Sentry in de EU, zonder bedragen of persoonsgegevens.

## Wat jullie zelf regelen

De vereniging is verantwoordelijk voor de persoonsgegevens in haar boekhouding; Stichting OpenHospi verwerkt ze in jullie opdracht. Bij de aanmelding accepteert een bestuurslid daarom de [verwerkersovereenkomst](https://opencash.nl/juridisch/verwerkersovereenkomst).

Voor jullie eigen privacyzaken zijn er modellen: een [DPIA](https://opencash.nl/juridisch/model-dpia), een [alinea over OpenCash voor jullie privacyverklaring](https://opencash.nl/juridisch/model-privacyverklaring) en een [verwerkingsregister](https://opencash.nl/juridisch/model-register).

Een persoonsgegeven dat niet in een boeking hoort, haalt de penningmeester eruit met [Gegevens verwijderen](./boeken.md#gegevens-verwijderen). Een relatie die geen lid meer is, wis je met [Persoonsgegevens wissen](./relaties.md#persoonsgegevens-wissen).

## Meer lezen of iets melden

- De [privacyverklaring](https://opencash.nl/juridisch/privacyverklaring) zegt welke gegevens OpenCash over jou bewaart en hoe lang.
- Een beveiligingsprobleem meld je aan security@opencash.nl (zie [Kwetsbaarheid melden](https://opencash.nl/juridisch/kwetsbaarheid-melden)).
- Een probleem met de toegankelijkheid meld je aan support@opencash.nl.
