<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Recommand (Peppol)

Via Peppol sturen leveranciers hun factuur als e-factuur rechtstreeks naar de vereniging. OpenCash ontvangt die via Recommand, een Peppol-serviceprovider. Recommand is een dienst van een andere partij: **de vereniging maakt zelf een account bij Recommand en betaalt het zelf**; de prijzen staan bij Recommand. Koppelen kan de penningmeester, nadat het OpenCash-team de vereniging heeft goedgekeurd.

Peppol werkt alleen met een KvK-nummer of een btw-id van de vereniging. Heeft de vereniging geen van beide, dan upload je e-facturen bij [Documenten](./documenten.md).

## Een account bij Recommand

Maak het account bij Recommand aan op het algemene of bestuursadres van de vereniging, zoals `bestuur@`, en niet op je eigen adres. Dan verandert er niets aan de koppeling als het bestuur wisselt. Registreer de vereniging in Recommand met haar KvK-nummer of btw-id.

## Koppelen

1. Open **Instellingen**, **Koppelingen** en kies bij Recommand (Peppol) **Koppelen**.
2. Log in bij Recommand met het account van de vereniging. Kies één team, dat van de vereniging, en sta toe dat OpenCash documenten leest en als gelezen markeert. Meer vraagt OpenCash niet.
3. Je komt terug in OpenCash. Die haalt de facturen meteen op.

![Recommand onder Koppelingen](/screenshots/nl/recommand.webp)

## Ophalen

OpenCash haalt de ontvangen facturen elke dag op, en meteen als je **Nu ophalen** kiest. Elke factuur komt in [Documenten](./documenten.md) en in [Te verwerken](./te-verwerken.md), net als een e-factuur die je zelf uploadt: OpenCash controleert de bedragen, bewaart het XML-bestand als brondocument en stelt de inkoopboeking voor. Een factuur die al in OpenCash staat, komt er niet nog een keer in.

De pagina toont het Peppol-adres waarop de vereniging ontvangt en wanneer OpenCash het laatst ophaalde. Kon OpenCash een factuur niet lezen, dan staat die onder **Niet ingelezen** met de afzender en de reden.

### Direct ophalen met een webhook

Wil je een nieuwe factuur meteen in OpenCash zien, maak dan in Recommand bij **Webhooks** een webhook aan met het **Adres** en de **Sleutel** van de pagina in OpenCash. OpenCash haalt dan op zodra Recommand een factuur ontvangt. Zonder webhook haalt OpenCash elke dag op.

## Actie nodig

Weigert Recommand de toegang, bijvoorbeeld omdat het account het team verliet of de koppeling 30 dagen niet werkte, dan toont de kaart **Actie nodig**. Kies **Opnieuw koppelen** en log in met het account van de vereniging. Is Recommand niet bereikbaar, dan zegt de pagina dat bij de laatste ophaalronde.

## Ontkoppelen

Kies op de pagina van Recommand **Ontkoppelen**. OpenCash trekt zijn toegang bij Recommand in. Wat al ingelezen is, blijft staan. Het account bij Recommand zeg je bij Recommand zelf op.
