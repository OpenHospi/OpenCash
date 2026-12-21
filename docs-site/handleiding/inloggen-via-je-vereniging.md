<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Inloggen via je vereniging instellen

Leden kunnen inloggen met de inlog die je vereniging al heeft. Zonder zo'n inlog logt iedereen in met een passkey. De penningmeester stelt het in bij **Instellingen**, **Inloggen**, nadat het OpenCash-team de vereniging heeft goedgekeurd.

Er zijn twee soorten, en ze werken verschillend:

- **Congressus:** ieder lid logt in met zijn eigen Congressus-account, op welk e-mailadres dan ook. Wie mag inloggen, volgt uit de ledenlijst in Congressus. Domeinen spelen geen rol.
- **Microsoft 365, Google Workspace of een andere uitgever:** de accounts horen bij het domein van je vereniging, zoals `@vereniging.nl`. Een geverifieerd domein stuurt die adressen naar je uitgever, en met de schakelaar van dat domein logt iedereen daar in zonder uitnodiging.

![Hoe loggen leden in?](/screenshots/nl/inloggen-instellen.webp)

Kies bij **Hoe loggen leden in?** je soort. De pagina toont daarna alleen de stappen die daarbij horen.

## Met Congressus

1. Maak in Congressus Manager een app voor OpenCash, zie [hieronder](#een-app-in-congressus). Zet daarin de **Redirect-URI** die OpenCash toont.
2. Vul het **Adres van je Congressus-website** in, waarop leden inloggen, en de **Client ID** en het **Client secret** van de app.

![Congressus koppelen](/screenshots/nl/inloggen-congressus-koppelen.webp)

3. Kies **Opslaan** en daarna **Testen**. Je bevestigt met je passkey en logt in via Congressus. Daarmee koppel je ook je eigen account.
4. Sla bij [Congressus](./congressus.md) onder **Koppelingen** de API-sleutel op, en laat **Leden mogen inloggen en declaraties indienen** aan. OpenCash leest dan de leden meteen in. Pas daarna kunnen leden inloggen.

![Inloggen met Congressus](/screenshots/nl/inloggen-congressus.webp)

Bovenaan staat dan **Werkt**, en hoeveel leden kunnen inloggen. Een lid kiest bij het inloggen **Inloggen via je vereniging**, zoekt de vereniging op en logt in bij Congressus.

### Een app in Congressus

Volgens de [kennisbank van Congressus](https://support.congressus.nl/nl/articles/2579968-oauth2-app-toevoegen):

1. Ga in Congressus Manager naar **Instellingen** > **Apps** en kies bij OAuth2 **OAuth2 app toevoegen**.
2. Geef de app een naam, zoals OpenCash, en zet de Redirect-URI van OpenCash bij **Redirect-URI's**.
3. Kies **Clienttype** Vertrouwelijk en **Inlogstandaard** OpenID Connect.
4. Zet **Refresh token toestaan** aan. Dan raakt een lid dat je in Congressus verwijdert binnen enkele minuten ook zijn sessie in OpenCash kwijt.
5. Kies bij **Maximum access scope** de scopes `openid`, `email` en `profile`, en `bank` als je het IBAN wilt laten invullen.

### IBAN uit Congressus invullen

Zet onder **IBAN uit Congressus invullen** de schakelaar **IBAN invullen bij declaraties** aan om het IBAN en de naam van een lid al in het declaratieformulier te zetten. Zet daarvoor eerst in je Congressus-app de scope `bank` aan bij **Maximum access scope**.

## Met Microsoft 365, Google Workspace of een andere uitgever

1. Maak bij je uitgever een app voor OpenCash, zie hieronder. Zet daarin de **Redirect-URI** die OpenCash toont.
2. Vul de gegevens van de app in: bij Microsoft de **Directory-ID (tenant)**, bij een andere uitgever de **Issuer-URL**, en altijd de **Client ID** en het **Client secret**. Bij Google is er geen adres nodig.
3. Kies **Opslaan** en daarna **Testen**. Je bevestigt met je passkey en logt in bij je uitgever. Daarmee koppel je ook je eigen account.
4. Voeg onder **Domeinen** het domein van je vereniging toe en verifieer het, zie [Domeinen](#domeinen).

![Inloggen met Microsoft 365](/screenshots/nl/inloggen-microsoft.webp)

### Een app in Microsoft Entra ID

1. Kies in het Microsoft Entra-beheercentrum **App registrations** > **New registration**.
2. Kies **Accounts in this organizational directory only** en bij **Redirect URI** het platform **Web** met de Redirect-URI van OpenCash.
3. Maak bij **Certificates & secrets** een **New client secret** en kopieer de **Value**. Zet in je agenda wanneer het geheim verloopt, en vervang het op tijd via **Gegevens wijzigen**.
4. Voeg bij **Token configuration** met **Add optional claim** voor het ID-token de claims `email` en `xms_edov` toe. Zonder die claims komt niemand binnen via het domein.
5. Neem van **Overview** de **Directory (tenant) ID** en de **Application (client) ID** over.

### Een app in Google Workspace

1. Kies in de Google Cloud-console bij **Google Auth Platform** de doelgroep **Internal**, zodat alleen accounts van je eigen Workspace inloggen.
2. Maak bij **Clients** een client van het type **Web application** en zet de Redirect-URI van OpenCash bij **Authorized redirect URIs**.
3. Neem de **Client ID** en het **Client secret** over.

Google geeft OpenCash geen refresh token. Haal je iemand weg uit Google Workspace, dan blijft die ingelogd tot zijn sessie in OpenCash afloopt.

### Domeinen

Een e-mailadres op een geverifieerd domein gaat bij het inloggen meteen naar je uitgever.

1. Kies **Domein toevoegen** en vul het domein in, zoals `vereniging.nl`.
2. Zet het TXT-record dat OpenCash toont in de DNS van het domein.
3. Kies **Controleren**. Het domein krijgt **Geverifieerd**.

Een geverifieerd domein laat nog niemand binnen. Zet **Iedereen met een @domein-account mag declaraties indienen** aan, dan logt iedereen die je uitgever op dat domein bevestigt in zonder uitnodiging, en kan declaraties indienen. Zet je het uit, dan eindigen hun sessies; rollen blijven. Zolang de schakelaar uit staat, nodig je leden uit met **Lijst of CSV** bij [Gebruikers en rollen](./gebruikers-en-rollen.md).

Wie zo binnenkwam en geen rol heeft, houdt toegang zolang je uitgever hem toelaat, ook met een passkey. Schakel je het account bij je uitgever uit, dan eindigen zijn sessies en weigert OpenCash zijn passkey. Heeft je uitgever hem 8 uur niet bevestigd, dan eindigen zijn sessies en logt hij eerst weer in via de vereniging; daarna werkt zijn passkey weer.

## Testen en wijzigen

Een nieuwe inlog staat op **Nog niet getest** tot één keer iemand er echt mee inlogde. Tot dan zien leden hem niet en sturen je domeinen niemand door. Met **Testen** log je opnieuw in. Na **Gegevens wijzigen** test je opnieuw. Met **Ontkoppelen** loggen leden weer in met een passkey.

## Rollen en een tweede factor

Een rol geef je altijd apart, bij [Gebruikers en rollen](./gebruikers-en-rollen.md). Wie een rol heeft en via de uitgever met alleen een wachtwoord inlogt, geeft daarna ook zijn passkey. Een lid zonder rol dient met alleen de inlog van de vereniging declaraties in.

Logt een bestuurslid nu met een passkey in en wil hij ook via de vereniging inloggen, dan koppelt hij dat zelf bij **Mijn account**, **Passkeys**, met **Koppelen** (zie [Passkeys](./passkeys.md)). Een Congressus-lid met hetzelfde e-mailadres als een bestaand account komt anders niet binnen.
