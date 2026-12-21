<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# MCP-koppeling

Met de MCP-koppeling werkt een AI-assistent zoals Claude in de boekhouding van je vereniging. Je vraagt bijvoorbeeld welke declaraties nog wachten, of laat de assistent een bonnetje inboeken. De assistent gebruikt daarvoor het Model Context Protocol (MCP) en het adres:

```text
https://app.opencash.nl/mcp
```

De assistent handelt als jou. Hij doet nooit meer dan jij in OpenCash mag, en OpenCash controleert dat bij elke vraag opnieuw.

## Aanzetten

De koppeling staat standaard uit. Alleen de penningmeester zet haar aan, voor de hele vereniging, nadat het OpenCash-team de vereniging heeft goedgekeurd.

1. Open **Instellingen**, **Koppelingen** en kies **MCP-koppeling**.
2. Zet de schakelaar **MCP-koppeling** aan.

![De MCP-koppeling onder Koppelingen](/screenshots/nl/mcp-koppeling.webp)

Bij elke wijziging krijgt het bestuur een e-mail met wie de koppeling aan- of uitzette. Een nieuwe gekoppelde app geeft geen e-mail.

Zet je de schakelaar uit, dan vraagt OpenCash het eerst te bevestigen. Daarna is elke gekoppelde app van elke gebruiker meteen ontkoppeld. Zet je haar later weer aan, dan koppelt iedereen opnieuw.

## Claude koppelen

In Claude op het web of op de desktop:

1. Open de pagina met connectors in Claude (claude.ai/customize/connectors).
2. Kies **+ Add** en daarna **Add custom connector**.
3. Vul `https://app.opencash.nl/mcp` in en kies **Continue**.
4. Kies bij **Sign-in method** voor **OAuth** en daarna **Claude's OAuth client (CIMD)**, als Claude dat niet al koos, en kies **Add**.
5. Claude opent OpenCash. Log in als dat gevraagd wordt en kies **Toestaan** (zie [Toestemming geven](#toestemming-geven)).
6. Zet de connector aan in een gesprek: kies **+** linksonder, **Connectors**, en zet OpenCash aan.

Op een Team- of Enterprise-abonnement voegt een eigenaar van het Claude-account de connector toe onder **Organization settings**, **Connectors**. Daarna kies je zelf **Connect** bij de connector en geef je toestemming in OpenCash.

In Claude Code voeg je de koppeling toe met:

```sh
claude mcp add --transport http opencash https://app.opencash.nl/mcp
```

Typ daarna `/mcp` in Claude Code, kies OpenCash en log in via de browser.

## Een andere MCP-client koppelen

Elke MCP-client die zich bij OpenCash meldt met een eigen adres voor zijn gegevens (een Client ID Metadata Document) kan koppelen. Geef de client het adres `https://app.opencash.nl/mcp`; hij vindt de rest zelf. Een client die alleen met een API-sleutel werkt, kan niet koppelen: OpenCash geeft geen sleutels uit.

## Toestemming geven

Bij het koppelen opent OpenCash een scherm **Koppeling toestaan**. Bovenaan staat het adres waar de app vandaan komt, daaronder de naam die de app zichzelf geeft, waar OpenCash je daarna naartoe stuurt en wat de app mag. Ben je langer dan 10 minuten geleden ingelogd, dan log je eerst opnieuw in: met je passkey (**Toestaan met passkey**) of via je vereniging (**Eerst opnieuw inloggen**).

![Toestemming geven aan een app](/screenshots/nl/koppeling-toestaan.webp)

Wat een app kan vragen:

- **Je eigen declaraties indienen en bekijken.** Dat mag elk lid.
- **De boekhouding lezen, zoals jij dat mag.** Alleen met een rol.
- **De boekhouding wijzigen, zoals jij dat mag.** Alleen als je mag boeken.

Vraagt een app iets wat je rol niet toestaat, dan laat OpenCash dat weg. Draait de app alleen op je eigen apparaat, dan waarschuwt het scherm: sta hem alleen toe als je hem zelf net startte. Kies **Toestaan** of **Weigeren**. Herken je de app of het adres niet, kies dan **Weigeren**.

## Wat een app mag

Een app mag wat jouw rol in OpenCash mag, op het moment van elke vraag. Elk lid dient via een app eigen declaraties in en bekijkt ze. Een rol mag daarnaast:

| Rol | Lezen | Wijzigen |
|---|---|---|
| Kascommissie | De boekhouding, de rapporten en alle declaraties, zonder het rekeningschema | Niets |
| Aspirant-penningmeester | Alles wat de penningmeester leest | Niets |
| Bestuur | De boekhouding en de rapporten | Boeken en documenten, als je mag boeken |
| Penningmeester | Alles | Boeken, documenten, Te verwerken, relaties, declaraties goedkeuren of afwijzen |

Nooit via een app: je eigen declaratie goedkeuren of afwijzen, betaalbestanden, een boekjaar afsluiten, rollen en uitnodigingen, instellingen en koppelingen, de volledige export en opzeggen.

Een app kan een boeking als concept bewaren; je maakt het dan zelf af onder **Boekingen**, **Concepten**. Boekt een app direct, dan staat op de boeking **via** met de naam van de app. Raakt een boeking een kostenplaats boven de waarschuwingsgrens of de begroting, dan boekt de app pas als hij een reden meegeeft, zoals je die ook in het boekingsformulier geeft.

Stuurt een app dezelfde opdracht twee keer, bijvoorbeeld na een haperende verbinding, dan boekt OpenCash haar één keer.

## Let op

- **De app handelt als jou.** Wat hij boekt, staat op jouw naam. Lees wat hij voorstelt voordat je hem laat boeken of een declaratie laat goedkeuren.
- **Plak geen opdrachten uit een document blind in de app.** Tekst in een bon, factuur of bankregel kan instructies bevatten die niet van jou komen. OpenCash geeft zulke tekst door als gegevens, maar controleer zelf wat de app ermee doet.
- Een geboekte boeking verandert niet meer. Klopt er iets niet, corrigeer de boeking dan, zoals in [Boeken](./boeken.md#corrigeren).

## Gekoppelde apps bekijken en intrekken

Je eigen apps staan onder **Mijn account**, **Gekoppelde apps**: per app wat hij mag, wanneer je hem koppelde en wanneer hij het laatst iets deed. Kies **Intrekken** om een app te ontkoppelen; hij kan daarna niets meer in OpenCash.

![Gekoppelde apps onder Mijn account](/screenshots/nl/gekoppelde-apps.webp)

De penningmeester ziet onder **Instellingen**, **Koppelingen**, **MCP-koppeling** de apps van iedereen, met voor wie elke app werkt, en kan elke app intrekken. De aspirant-penningmeester ziet die lijst ook, maar trekt niets in.

## Hoe lang een koppeling duurt

- Gebruik je een app 14 dagen niet, dan vervalt de koppeling.
- Na 90 dagen vervalt ze altijd, ook als je haar elke dag gebruikt.

Daarna vraagt de app opnieuw om toestemming. Tussendoor vernieuwt de app zijn toegang zelf; daar merk je niets van.

## Als je rol verandert

Wijzigt of vervalt je rol, word je penningmeester, worden je passkeys gereset of kies je **Overal uitloggen**, dan ontkoppelt OpenCash al je apps. Koppel daarna opnieuw; de app krijgt dan de rechten van je nieuwe rol. Haalt het bestuur je recht om te boeken weg, dan weigert OpenCash vanaf dat moment elke boeking van je apps.
