<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Recommand (Peppol)

Via Peppol sturen leveranciers hun factuur als e-factuur rechtstreeks naar de vereniging. OpenCash ontvangt die via Recommand, een Peppol-serviceprovider. Recommand is een dienst van een andere partij: **de vereniging maakt zelf een account bij Recommand en betaalt het zelf**; de prijzen staan bij Recommand. Koppelen kan de penningmeester, nadat het OpenCash-team de vereniging heeft goedgekeurd.

Peppol werkt alleen met een KvK-nummer of een btw-id van de vereniging. Heeft de vereniging geen van beide, dan upload je e-facturen bij [Documenten](./documenten.md).

## Een account bij Recommand

Maak het account bij Recommand aan op het algemene of bestuursadres van de vereniging, zoals `bestuur@`, en niet op je eigen adres. Dan verandert er niets aan de koppeling als het bestuur wisselt. Registreer de vereniging in Recommand met haar KvK-nummer of btw-id.

## Koppelen

1. Open **Instellingen**, **Koppelingen**, kies de kaart van Recommand (Peppol) en kies **Koppelen**.
2. Log in bij Recommand met het account van de vereniging. Kies één team, dat van de vereniging, en sta toe dat OpenCash documenten leest en als gelezen markeert, de bedrijven van het team leest en zijn eigen webhook aanmaakt en verwijdert. Meer vraagt OpenCash niet.
3. Je komt terug in OpenCash. Die controleert dat een bedrijf in het team ontvangt op het KvK-nummer of btw-id van de vereniging, en haalt dan de facturen meteen op. Is dat niet zo, dan koppelt OpenCash niets en zegt de pagina dat.

![Recommand onder Koppelingen](/screenshots/nl/recommand.webp)

## Ophalen

OpenCash haalt de ontvangen facturen elke dag op, en meteen als je **Nu ophalen** kiest. Elke factuur komt in [Documenten](./documenten.md) en in [Te verwerken](./te-verwerken.md), net als een e-factuur die je zelf uploadt: OpenCash controleert de bedragen, bewaart het XML-bestand als brondocument en stelt de inkoopboeking voor. Een factuur die al in OpenCash staat, komt er niet nog een keer in.

De pagina toont het Peppol-adres waarop de vereniging ontvangt, zodra de koppeling staat, en wanneer OpenCash het laatst ophaalde. Kon OpenCash een factuur niet lezen, dan staat die onder **Niet ingelezen** met de afzender en de reden.

OpenCash meldt zich bij het koppelen zelf aan bij Recommand, zodat het een nieuwe factuur ophaalt zodra Recommand die ontvangt. Daarnaast haalt OpenCash elke dag op. Je hoeft in Recommand niets in te stellen.

## Actie nodig

Weigert Recommand de toegang, bijvoorbeeld omdat het account het team verliet of de koppeling 30 dagen niet werkte, dan toont de kaart **Actie nodig**. Kies **Opnieuw koppelen** en log in met het account van de vereniging. Is Recommand niet bereikbaar, dan zegt de pagina dat bij de laatste ophaalronde.

## Ontkoppelen

Kies op de pagina van Recommand **Ontkoppelen**. OpenCash trekt zijn toegang bij Recommand in. Wat al ingelezen is, blijft staan. Het account bij Recommand zeg je bij Recommand zelf op.
