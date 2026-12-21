<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Veiligheid en privacy

In gewone woorden: wat OpenCash doet om de boekhouding van je vereniging veilig te houden, en wat jullie zelf regelen. De technische details staan in de [architectuur](/docs/ARCHITECTURE) (Engels).

## Waar staan onze gegevens? {#hosting}

- OpenCash draait bij Hetzner in Falkenstein, Duitsland: de app, de database en jullie documenten op één server, de sleutels op een eigen server ernaast.
- De back-ups staan versleuteld bij Hetzner in Neurenberg, Duitsland.
- E-mails van OpenCash gaan via Google Workspace.
- Foutmeldingen gaan naar Sentry in de EU, zonder bedragen of persoonsgegevens.

Details: [Stack and hosting](/docs/ARCHITECTURE#_2-stack-and-hosting).

## Wat is versleuteld? {#encryption}

- Elke vereniging heeft een eigen sleutel. Namen, IBAN's, omschrijvingen, documenten en bankbestanden staan daarmee versleuteld (AES-256).
- Bedragen en datums staan onversleuteld, zodat de database kan controleren dat elke boeking in balans is.
- Elk geüpload bestand wordt op malware gecontroleerd.

Details: [Encrypted en Keys](/docs/ARCHITECTURE#_4-1-the-admin-never-reads-a-vereniging-s-books).

## Kan het OpenCash-team meelezen? {#team-access}

- Nee. De sleutel van jullie vereniging staat op een aparte server. De app kan hem gebruiken, het beheerscherm van OpenCash niet.
- Het beheerscherm toont alleen gegevens over jullie account, zoals de naam van de vereniging, de status en het aantal boekingen.
- Alleen de beheerder van de stichting heeft toegang tot de sleutelserver. Elk gebruik van een sleutel wordt gelogd, en ongewoon gebruik geeft een melding.
- Er is geen supporttoegang. Heb je hulp nodig, deel dan zelf je scherm.
- OpenCash is geen zero-knowledge-dienst: de app opent jullie gegevens om ze te tonen en te verwerken, ook als niemand is ingelogd.

Details: [The admin never reads a vereniging's books](/docs/ARCHITECTURE#_4-1-the-admin-never-reads-a-vereniging-s-books) en [OpenBao](/docs/operations/openbao).

## Hoe log je in? {#sign-in}

- Er zijn geen wachtwoorden. Je logt in met een passkey of via de inlog van je vereniging.
- Een rol met toegang tot de hele boekhouding vraagt altijd een tweede stap: een passkey, of de inlog van je vereniging met tweestapsverificatie.
- Na 30 minuten niets doen ben je uitgelogd, en na 8 uur altijd.
- Logt iemand in vanuit een nieuwe browser, dan krijgt diegene een e-mail.

Details: [Sign-in](/docs/ARCHITECTURE#_4-4-sign-in).

## Wie in de vereniging ziet wat? {#roles}

- Het bestuur, de aspirant-penningmeester en de kascommissie lezen de hele boekhouding. De aspirant-penningmeester en de kascommissie veranderen niets.
- De penningmeester boekt, en een bestuurslid bij wie de penningmeester [Mag boeken](./gebruikers-en-rollen.md#mag-boeken) aanzet.
- Een lid ziet alleen de eigen declaraties.
- Alleen de penningmeester verandert of beëindigt een [rol](./gebruikers-en-rollen.md).

Details: [Roles](/docs/ARCHITECTURE#_4-5-kostenplaatsen).

## Zijn er back-ups? {#backups}

- Elke nacht maakt OpenCash een versleutelde back-up. Die staat 35 dagen bij Hetzner in Neurenberg.
- Elke maand zet OpenCash de nieuwste back-up op proef terug.

Details: [Backups](/docs/ARCHITECTURE#_4-11-retention-leaving-and-export).

## Wordt bijgehouden wie wat doet? {#audit-log}

- Elke boeking en elke wijziging van rollen komt in een logboek.
- Niemand kan via OpenCash een regel daarin aanpassen of wissen.
- Elk uur legt OpenCash de stand van het logboek vast op een aparte server. Wist of wijzigt iemand daarna een regel buiten OpenCash om, dan merkt de volgende controle dat.

Details: [Audit chain](/docs/ARCHITECTURE#_4-2-post-quantum).

## Wat als we stoppen? {#leaving}

- Een bestuurslid zet een einddatum onder [Export en opzeggen](./export-en-opzeggen.md). Tot die dag werkt alles.
- Daarna kunnen jullie nog 30 dagen alles lezen en downloaden.
- Dan wist OpenCash jullie gegevens, de sleutel eerst. De back-ups verlopen binnen 35 dagen.
- Een justitiële vordering kan het wissen uitstellen: zolang die loopt, wist OpenCash niets.

Details: [Retention, leaving and export](/docs/ARCHITECTURE#_4-11-retention-leaving-and-export) en [Demands from justice](/docs/ARCHITECTURE#_4-14-demands-from-justice).

## Hoe is de verbinding beveiligd? {#connection}

- Het verkeer tussen je browser en OpenCash is versleuteld met TLS 1.3, met een sleuteluitwisseling die ook tegen toekomstige quantumcomputers bestand is (X25519MLKEM768).
- Na elke update en elke dag controleert OpenCash dat opencash.nl en app.opencash.nl die sleuteluitwisseling gebruiken.

Details: [Post-quantum](/docs/ARCHITECTURE#_4-2-post-quantum).

## Wat jullie zelf regelen

De vereniging is verantwoordelijk voor de persoonsgegevens in haar boekhouding; Stichting OpenHospi verwerkt ze in jullie opdracht. Bij de aanmelding accepteert een bestuurslid daarom de [verwerkersovereenkomst](https://opencash.nl/juridisch/verwerkersovereenkomst).

Voor jullie eigen privacyzaken zijn er modellen: een [DPIA](https://opencash.nl/juridisch/model-dpia), een [alinea over OpenCash voor jullie privacyverklaring](https://opencash.nl/juridisch/model-privacyverklaring) en een [verwerkingsregister](https://opencash.nl/juridisch/model-register).

Een persoonsgegeven dat niet in een boeking hoort, haalt de penningmeester eruit met [Gegevens verwijderen](./boeken.md#gegevens-verwijderen). Een relatie die geen lid meer is, wis je met [Persoonsgegevens wissen](./relaties.md#persoonsgegevens-wissen).

## Meer lezen of iets melden

- De [privacyverklaring](https://opencash.nl/juridisch/privacyverklaring) zegt welke gegevens OpenCash over jou bewaart en hoe lang.
- Een beveiligingsprobleem meld je aan security@opencash.nl (zie [Kwetsbaarheid melden](https://opencash.nl/juridisch/kwetsbaarheid-melden)).
- Een probleem met de toegankelijkheid meld je aan support@opencash.nl.
