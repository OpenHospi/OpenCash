<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Congressus

Congressus koppel je op twee manieren, apart of samen:

- **Inloggen met Congressus:** leden en bestuur loggen in via jullie Congressus-website. Leden komen alleen binnen als ook de API-sleutel is opgeslagen. Zie [Inloggen via je vereniging instellen](./inloggen-via-je-vereniging.md).
- **De API-sleutel:** OpenCash leest de leden en de verkoopfacturen uit Congressus.

Beide stelt de penningmeester in, nadat het OpenCash-team de vereniging heeft goedgekeurd. OpenCash leest leden en facturen en verandert daar niets aan. Het enige dat OpenCash in Congressus aanmaakt, is een webhook, zodat Congressus een gewijzigd lid meteen meldt.

## De API-sleutel opslaan

1. Maak in Congressus Manager een eigen gebruiker voor OpenCash, in een eigen gebruikersgroep. Geef die groep onder **Instellingen** > **Gebruikersgroepen**, tabblad **Rechten**, **Alleen bekijken** voor Leden en de verkoopfacturen, en **Volledige toegang** voor Webhooks. Maak daarvoor een API-sleutel aan (zie [Toegang tot de Congressus API](https://support.congressus.nl/nl/articles/2781242-toegang-tot-de-congressus-api)).
2. Open in OpenCash **Instellingen**, **Koppelingen**, kies de kaart van Congressus, kies **Koppelen** en plak de **API-sleutel**.

![Congressus onder Koppelingen](/screenshots/nl/congressus.webp)

OpenCash controleert de sleutel bij Congressus, bewaart hem versleuteld en toont hem niet meer. Met **Vervangen** zet je een nieuwe sleutel, met **Ontkoppelen** vergeet OpenCash hem. Is de sleutel verlopen, dan zegt de pagina dat; verleng hem in Congressus Manager en sla hem opnieuw op.

## Leden

OpenCash leest elke nacht de leden uit de **Lidstatussen** die je aanvinkt en met **Opslaan** bewaart; standaard elke status behalve gearchiveerd en overleden. Elk lid wordt een [relatie](./relaties.md) met zijn lidnummer en IBAN. Een gewijzigd lid meldt Congressus meteen via de webhook. Weigert Congressus die webhook, dan zegt de pagina dat; geef de gebruikersgroep dan volledige toegang tot Webhooks.

Zet **Leden mogen inloggen en declaraties indienen** aan, dan loggen leden uit die statussen in via jullie Congressus-website, zonder uitnodiging. Dat werkt alleen als Congressus ook onder **Inloggen** gekoppeld is. Een rol geef je apart onder Gebruikers en rollen.

## Verkoopfacturen

OpenCash leest elke nacht de verkoopfacturen van de open boekjaren, of meteen met **Nu ophalen**, dat ook de leden opnieuw inleest. Daarvoor heeft je Congressus de financiële module nodig. Weigert OpenCash een factuur, dan noemt de pagina het nummer en het veld; pas de factuur aan in Congressus en kies **Nu ophalen**.

Elke factuur wacht in [Te verwerken](./te-verwerken.md) onder **Congressus-facturen** als voorstel: de debiteur, de btw per tarief en de opbrengst, op Contributie, Donaties of de rekening die je per soort factuur en tarief onthield.

- Kies **Boeken**, eventueel met **Onthouden** voor de volgende facturen van die soort.
- Een factuur die je niet in OpenCash wilt, kies je **Overslaan**.
- Een creditfactuur boekt andersom.
- Een oninbare factuur boek je met **Afboeken** op Oninbare contributie.

## Incasso en storno

Int Congressus de facturen met een automatische incasso, dan herkent Te verwerken de bankregel van de incasso en stelt **Boeken als incasso** voor: de facturen gaan in één klik van Debiteuren af. Bij een storno kies je **Boeken als storno**; de factuur staat dan weer open. Wijkt een bankregel af van de facturen, dan toont OpenCash het verschil.
