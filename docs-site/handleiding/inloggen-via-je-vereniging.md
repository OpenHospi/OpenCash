<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Inloggen via je vereniging instellen

Leden en bestuur kunnen inloggen met de inlog die je vereniging al heeft: de Congressus-website, Google Workspace, Microsoft Entra ID of een andere OpenID Connect-uitgever. Zonder zo'n inlog logt iedereen in met een passkey. De penningmeester stelt het in bij **Instellingen**, **Inloggen**, nadat het OpenCash-team de vereniging heeft goedgekeurd.

## De uitgever koppelen

1. Kies bij **Soort** Congressus of **Andere OpenID Connect-uitgever**.
2. Kopieer de **Redirect-URI** die OpenCash toont.
3. Maak bij je uitgever een app voor OpenCash aan en zet die Redirect-URI erin. Voor Congressus: zie hieronder.
4. Vul in OpenCash de **Website of issuer-URL**, de **Client ID** en het **Client secret** in en kies **Opslaan**.

![Inloggen via je vereniging in de instellingen](/screenshots/nl/inloggen-instellen.webp)

Daarna staat er **Gekoppeld**. Met **Ontkoppelen** loggen leden weer in met een passkey.

### Een app in Congressus

Volgens de [kennisbank van Congressus](https://support.congressus.nl/nl/articles/2579968-oauth2-app-toevoegen):

1. Ga in Congressus Manager naar **Instellingen** > **Apps** en kies bij OAuth2 **OAuth2 app toevoegen**.
2. Geef de app een naam, zoals OpenCash, en zet de Redirect-URI van OpenCash bij **Redirect-URI's**.
3. Kies **Clienttype** Vertrouwelijk en **Inlogstandaard** OpenID Connect.
4. Zet **Refresh token toestaan** aan. Dan raakt een lid dat je in Congressus verwijdert binnen enkele minuten ook zijn sessie in OpenCash kwijt.
5. Kies bij **Maximum access scope** de scopes `openid`, `email` en `profile`, en `bank` als je het IBAN wilt laten invullen (zie hieronder).
6. Kopieer de **Client ID** en het **Client secret** naar OpenCash. Bij **Website of issuer-URL** vul je het adres van de Congressus-website in waarop leden inloggen.

## Domeinen

Een e-mailadres op een geverifieerd domein gaat bij het inloggen meteen naar de inlog van je vereniging.

1. Kies **Domein toevoegen** en vul het domein in, zoals `vereniging.nl`.
2. Zet het TXT-record dat OpenCash toont in de DNS van het domein.
3. Kies **Controleren**. Het domein krijgt **Geverifieerd**.

Zet je bij een geverifieerd domein **Iedereen met een @domein-account mag declaraties indienen** aan, dan logt iedereen die je uitgever op dat domein bevestigt in zonder uitnodiging, en kan declaraties indienen. Zet je het uit, dan eindigen hun sessies; rollen blijven.

## IBAN uit Congressus invullen

Zet **IBAN uit Congressus invullen** aan om het IBAN en de naam van een lid al in het declaratieformulier te zetten. Zet daarvoor eerst in je Congressus-app de scope `bank` aan bij **Maximum access scope**.

## Rollen en een tweede factor

Een rol geef je altijd apart, bij [Gebruikers en rollen](./gebruikers-en-rollen.md). Wie een rol heeft en via de uitgever met alleen een wachtwoord inlogt, geeft daarna ook zijn passkey. Een lid zonder rol dient met alleen de inlog van de vereniging declaraties in.
