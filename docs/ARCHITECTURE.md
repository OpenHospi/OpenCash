<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# OpenCash: architectuur (concept v0)

> Status: we verzamelen nog requirements. Alles hieronder is een voorstel. De open vragen staan onderaan.

## 1. Product in één zin

Boekhouding als SaaS (opencash.nl) voor Nederlandse **verenigingen**, vooral studie- en studentenverenigingen met commissies. Geen stichtingen, BV's of ZZP'ers. Altijd gratis. Gehost bij Hetzner. Bedrijfsbeheerders mogen **nooit** in de boekhouding van een klant kunnen kijken.

## 2. Stack

| Onderdeel | Keuze | Opmerking |
|---|---|---|
| Framework | **Laravel for Rust** (gescaffold met `laravel new opencash --rust`, Laravel CLI 0.5.5, crate `laravel-rust` 0.3) | Nog **beta (0.x)**: API's kunnen tot 1.0 breken. Versies pinnen en upgrades plannen. |
| Frontend app | Inertia + React + TypeScript + Tailwind (standaard scaffold) | |
| Landingspagina | Zelfde Laravel Rust app, aparte route-groep/layout | Of later los (statisch) als SEO/snelheid dat vraagt. |
| Database | PostgreSQL (standaard) | Row-level security per tenant als extra slot. |
| Queue | `database` om te starten, `redis` later | Voor Mollie-webhooks, de Congressus-sync en KvK-checks. |
| Hosting | Hetzner Cloud (EU, DE/FI) | Zelf gehost: binary + `queue:work` + cron `schedule:run`. Docker staat niet in de docs, dus die maken we zelf. |
| Bestanden | Hetzner Object Storage (S3-compatibel) | Lokale `storage/` is niet persistent. |

## 3. Overzicht

```mermaid
flowchart LR
  subgraph Public
    L[Landingspagina opencash.nl]
  end
  subgraph Klant["Klant-app (app.opencash.nl)"]
    UI[Inertia/React UI]
  end
  subgraph Core["Laravel Rust backend"]
    AUTH[Inloggen: e-mail eerst\nOIDC-uitgever van de vereniging of passkey]
    LEDGER[Grootboek-kern\ndubbel boekhouden]
    RULES[Regels-engine\ngegenereerd uit bronregels]
    COMM[Commissies\nkostenplaatsen + budgetten]
    INT[Integraties]
    Q[(Queue workers)]
  end
  subgraph Data
    DB[(PostgreSQL\ntenant-data versleuteld)]
    KMS[Sleutelbeheer\nper-tenant sleutels]
    S3[(Object storage)]
  end
  subgraph Admin["Admin-dashboard (apart)"]
    ADM[Alleen metadata:\ngebruik, status, beoordeling]
  end
  subgraph Extern
    KVK[KvK: free.bedrijfsdata.nl\nlater OpenKvK]
    MOL[Mollie]
    CON[Congressus\nledenadministratie]
    BANK[Bankafschriften uploaden\nlater PSD2]
  end
  UI --> AUTH --> LEDGER
  LEDGER --> RULES
  LEDGER --> COMM
  INT --> Q --> LEDGER
  INT --- KVK & MOL & CON & BANK
  LEDGER --> DB
  DB -. sleutels .- KMS
  ADM -->|geen toegang tot boekhouding| DB
```

## 4. Kernbeslissingen

**Mensen beslissen, OpenCash herinnert (eigenaar, 2026-12-15).** OpenCash weigert alleen waar de wet of het dubbel boekhouden dat eist, zoals een boeking die niet in balans is of een wijziging van een geboekte post. Al het andere is een waarschuwing die de gebruiker met een reden opzij zet; de reden komt in het auditlog. Een checklist wordt door mensen afgevinkt, en niets sluit vanzelf.

### 4.1 Admin zonder toegang tot boekhoudingen
- Het admin-dashboard is een **aparte app/rol met een eigen DB-gebruiker**. Die gebruiker heeft alleen `SELECT` op metadata-tabellen of views en `INSERT` op de tabellen met beoordelingsbesluiten en het admin-auditlog, geen rechten op boekhoud-, document- of sleuteltabellen. De applicatierol voert een besluit door in de status van de tenant.
- Boekhouddata wordt **per tenant versleuteld (envelope encryption)**. De sleutels staan in een sleutelbeheerder waar de admin-app geen rechten op heeft.
- Supporttoegang alleen via **"break-glass"** (eigenaar, 2026-12-15):
  - **Wie stemt toe:** standaard twee bestuursleden. Eén is genoeg voor een smalle toegang (één document, één commissie of één boekjaar), en alleen als het bestuur heeft vastgelegd dat een bestuurder volgens de statuten alleen mag handelen (BW 2:45 lid 2). De hele boekhouding vraagt altijd twee (ASVS 5.0 2.3.5). Voorzitter en penningmeester hebben hier geen voorrang (4.5).
  - **Waarmee:** een nieuwe passkey-handtekening met gebruikersverificatie over de hash van het toestemmingsrecord (vereniging, bereik, einddatum, supportmedewerker, aanvraag) (ASVS 5.0 7.5.3). De sleuteldienst controleert die en geeft een bewijs met een ML-DSA-handtekening.
  - **Grenzen:** alleen lezen, hoogstens 72 uur, en elk bestuurslid kan de toegang eerder intrekken. Het bestuur en de kascommissie krijgen een melding, en de vereniging ziet in haar instellingen wie wat wanneer las.
  - **Een vereniging met één bestuurslid:** één toestemming plus 24 uur wachttijd, met een melding aan het rol-adres (4.3).
- **Besloten (2026-12-14): optie B, geen zero-knowledge.** Per vereniging eigen AES-256-sleutels, ingepakt door een eigen sleuteldienst (OpenBao op een eigen Hetzner-server, los van de app). De app kan ze gebruiken, admins niet. Onderbouwing: `docs/research/tenant-data-protection.md`.
- Zero-knowledge is overwogen en afgewezen: achtergrondtaken (Mollie-webhooks, de Congressus-sync) moeten data schrijven terwijl niemand is ingelogd.
- **Wat versleuteld is (eigenaar, 2026-12-15).** Onder de sleutels van de vereniging: omschrijvingen en memoteksten, namen van tegenpartijen, IBAN's, elk veld over een persoon, documenten, en de geheimen van koppelingen (OIDC client secret, API-sleutel van Congressus, tokens van Mollie). Een blinde index bestaat alleen voor exact zoeken op IBAN, factuurnummer en lidnummer. Leesbaar in de database blijven: bedragen (`bigint` in centen, zodat de database de balans van een boeking controleert), datums, boekjaar, id's van rekeningen en commissies, status en tenant-id.
- **De sleuteldienst (eigenaar, 2026-12-15).**
  - OpenBao draait op één server, los van de servers van de app. Staat die stil, dan kan de app geen versleutelde velden lezen of schrijven tot hij terug is.
  - Na een herstart moet OpenBao ontgrendeld worden ([OpenBao, Seal/Unseal](https://openbao.org/docs/concepts/seal/)). Hoe, is nog open (7, vraag 1): twee van de drie sleutelhouders doen het met de hand, of het gaat automatisch met een sleutel op die server.
  - Er komt een geschreven en geoefend draaiboek voor het ontgrendelen en het terugzetten (OWASP Secrets Management Cheat Sheet §2.9; #96).
  - De afwijkingen van ASVS 5.0 niveau 3 staan in 6; de route met een HSM staat open in #96.
- **Geen herstelsleutel per vereniging (eigenaar, 2026-12-15).** Een nieuw bestuur krijgt toegang via 4.3 en de vereniging heeft de export (4.11). Post-quantum HPKE is bovendien nog een concept (`draft-ietf-hpke-pq-05`).

### 4.2 Post-quantum
- **In transit:** TLS 1.3 met hybride key exchange **X25519MLKEM768** (RFC 10024), via rustls met de aws-lc-rs-provider; Laravel for Rust 0.3 installeert anders ring, dat geen ML-KEM heeft (#18). TLS zelf termineren (rustls/Caddy), niet op een load balancer die geen PQ ondersteunt. Dat moet nog geverifieerd worden voor de Hetzner LB.
- **At rest:** AES-256-GCM. Symmetrische crypto met 256-bit sleutels geldt als PQ-bestendig.
- **Handtekeningen** (audit-log, exports): ML-DSA (FIPS 204), eventueel hybride met ECDSA P-384 (OWASP Post-Quantum Cryptography Cheat Sheet; Ed25519 is daar afgeraden).
- Grootste risico is "harvest now, decrypt later". Daarom heeft PQ-TLS de hoogste prioriteit.
- **Handtekeningen bij het inloggen (eigenaar, 2026-12-15).** Klassieke handtekeningen van anderen zijn een uitzondering op de PQ-eis: RS256 op een ID-token van een uitgever en ES256 van een passkey, tot de einddatum die NIST noemt (deprecated na 2030, NIST IR 8547 §3.1.2). Wat OpenCash zelf ondertekent (auditlog, exports), gebruikt ML-DSA. Een ID-token met HS256 of `none` wordt geweigerd (#80).

### 4.3 Onboarding en KvK-check
- Nu: `GET https://free.bedrijfsdata.nl/v1.1/kvk?kvk=…`. Die geeft `status`, `found` en een lijst `kvk[]` met `{id, coc, vestiging, name, city, type, active}` (vorm alleen bekend uit gebruik). De check slaagt alleen als `found` waar is en een item met `coc` gelijk aan het opgegeven nummer `type == "Rechtspersoon"` en `active == 1` heeft; elke andere vorm of waarde gaat naar de controle.
- Beperkingen: geen rechtsvorm, geen SBI, geen adres, en geen gedocumenteerde voorwaarden of rate limit. Behandelen als *best effort*, met een fallback naar handmatige review.
- Later: OpenKvK v3: eerst `GET api.overheid.io/v3/openkvk?filters[kvknummer]=…` voor de `slug`, dan `GET /v3/openkvk/{slug}` met `rechtsvormCode`/`rechtsvormOmschrijving`, `sbi` en adres (header `ovio-api-key`). Welke `rechtsvormCode`-waarden een vereniging zijn, staat in geen gevendorde bron en wordt vastgelegd voordat de check erop vertrouwt. Achter één `KvkProvider`-trait, zodat we makkelijk kunnen wisselen.

- **Aanmelden met controle achteraf (eigenaar, 2026-12-14).** Een nieuwe vereniging begint meteen; wat derden bereikt, wacht op een mens van het OpenCash-team. Het grootste risico van een gratis aanmelding is misbruik van uitnodigingsmail (spam of phishing vanaf het OpenCash-domein) en het claimen van het KvK-nummer van een echte vereniging (het handelsregister is openbaar, Handelsregisterwet 2007 art. 21). Inloggen gaat via de OIDC-uitgever van de vereniging of een passkey, zonder wachtwoorden, en er is geen openbare inhoud, dus een volledige wachtkamer is niet nodig (OWASP Business Logic Security Cheat Sheet, "Protect Abuse-friendly Features"; ASVS 5.0 2.4.1).
  - **Statussen:** `pending`, `active`, `rejected`, `suspended`. De server handhaaft ze, nooit alleen de UI (ASVS 5.0 8.3.1).
  - **In afwachting (`pending`)** werkt alles intern: boekjaar, rekeningschema, commissies en budgetten, bankimport, boeken en rapporten, plus één uitnodiging voor een tweede bestuurslid en 50 MB opslag. Andere uitnodigingen en e-mail, de koppelingen met Mollie en de Congressus-API, en het gewone quotum gaan open na goedkeuring.
  - **Snelle route (eigenaar, 2026-12-15):** een aanmelding waarvan de KvK-check slaagt, de naam geen andere rechtsvorm noemt (Stichting, B.V., N.V., Coöperatie), het nummer nog niet in gebruik is, de daglimiet niet bereikt is, en de aanvrager inlogt via de Congressus-uitgever van de vereniging, komt vooraan in de wachtrij van de controle. Ze wordt niet vanzelf `active`: een inlog via een Congressus-site bewijst niet dat die site bij het opgegeven KvK-nummer hoort. Geen uitnodigingscodes.
  - **Automatisch afwijzen gebeurt nooit:** een check keurt goed of stuurt naar de controle. Een storing bij de KvK-bron gaat naar de controle, nooit door als geslaagd. Dit is ons eigen ontwerp: AVG art. 22 beschermt natuurlijke personen, en de aanmelding is van de vereniging.
  - **Eén administratie per KvK-nummer.** Een tweede aanmelding met hetzelfde nummer gaat als claim naar de controle, met dezelfde neutrale melding als elke controle, zodat niet te zien is wie OpenCash gebruikt (ASVS 5.0 6.3.8).
  - **De controle** ziet alleen metadata (4.1): naam, KvK-uitslag, plaats, inlogtype en uitgever, e-maildomein, bestuursrol, of een tweede bestuurslid bevestigde, bij een vereniging zonder KvK een korte omschrijving en één openbare link, en alleen bij een claim de naam van de aanvrager, omdat die met de bestuurders in het handelsregister wordt vergeleken. Die naam wordt 30 dagen na de definitieve beslissing verwijderd (eigenaar, 2026-12-15). Doel: binnen 1 werkdag; elke beslissing staat in het auditlog van de admin.
  - **Het controleteam (eigenaar, 2026-12-15):** minstens twee vrijwilligers van Stichting OpenHospi die een geheimhoudingsverklaring tekenden (AVG art. 28 lid 3 onder b). Ze loggen in met een fysieke beveiligingssleutel (ASVS 5.0 6.3.3, 8.4.2), hebben korte sessies en geen identiteit in OpenBao. Wie lid is van de aanvragende vereniging, beoordeelt haar niet.
  - **Afwijzen** doet een mens, met een vaste reden en eventueel een toelichting. De administratie wordt alleen-lezen met 30 dagen voor export en bezwaar, geteld vanaf de definitieve beslissing; een tweede admin beslist over het bezwaar (ASVS 5.0 2.3.5), en zolang een bezwaar loopt, wordt niets verwijderd. Daarna worden de administratie, de sleutel en de documenten verwijderd. De bewaarplicht (BW 2:10 lid 3, AWR art. 52 lid 4) ligt bij de vereniging, niet bij OpenCash (4.11).
  - **Een afgewezen aanvraag (eigenaar, 2026-12-15):** naam en e-mailadres van de aanvrager worden 30 dagen na de definitieve beslissing verwijderd, de beslissing zelf na 12 maanden (AVG art. 5 lid 1 onder e). Het auditlog verwijst naar de aanvraag met een id, zodat die gegevens te verwijderen zijn zonder de keten te breken.
  - **Verwerkersovereenkomst (eigenaar, 2026-12-15):** bij de aanmelding accepteert de vereniging de verwerkersovereenkomst, voordat ze gegevens invoert (AVG art. 28 lid 3 en lid 9). Wie accepteert en hoe, staat in 4.13.
  - **Wat de aanmelding nog meer vraagt:** de begindatum van het boekjaar (4.9) en een rol-adres van de vereniging, zoals `bestuur@`, voor de meldingen over bewaren en inactiviteit (4.11).
  - **Een nieuw bestuur neemt over (eigenaar, 2026-12-15).** Het OpenCash-team geeft nooit zelf toegang tot een administratie. Een nieuw bestuur claimt de administratie met goedkeuring van een huidige rolhouder, met een inlog via de uitgever van de vereniging in een groep die aan het bestuur gekoppeld is (4.4), of met een domeinbewijs (DNS-TXT, 4.4). Lukt geen van drieën, dan vergelijkt een mens van het OpenCash-team de aanvrager met de bestuurders die het handelsregister noemt. De KvK-check alleen is nooit genoeg: de gratis bron noemt geen bestuurders. OpenCash raadt elke vereniging aan om minstens twee bestuursleden toegang te geven.
  - **Gegevens (AVG art. 5 lid 1 onder c):** geen geboortedatum, kopie identiteitsbewijs of uittreksel. Geen captcha bij de start.
  - **Limieten (eigenaar, 2026-12-15).** Elke limiet is een configuratiewaarde, geen vaste waarde in de code (OWASP Multi-Tenant Application Security Cheat Sheet §5; OWASP Business Logic Security Cheat Sheet; ASVS 5.0 2.1.3, 2.3.2, 2.4.1). De standaard:

    | Waarop | Limiet | Bij overschrijding |
    |---|---|---|
    | Bron-IP (IPv4 `/32`, IPv6 `/64`) | 3 administraties per 24 uur en 10 bevestigingsmails per uur | HTTP 429 met `Retry-After` |
    | Bevestigd e-mailadres | 1 aanmelding tegelijk in afwachting en 3 per 30 dagen | geweigerd |
    | Alle aanmeldingen samen | meer dan 3 keer de mediaan per dag over 28 dagen, of meer dan 50 per dag | melding aan het team |
    | Alle aanmeldingen samen | 200 per dag | "probeer het morgen opnieuw" |
    | Een vereniging in afwachting | 1 uitnodiging, geen andere mail, 50 MB opslag | geweigerd |

    De sleutel van een vereniging in OpenBao Transit ontstaat bij de eerste keer dat ze gegevens opslaat, niet bij de aanmelding.

### 4.4 Inloggen: e-mail eerst, dan de uitgever of een passkey
- Laravel Rust heeft Google, GitHub en Microsoft (Entra, `MICROSOFT_TENANT`) ingebouwd. Custom OIDC kan via de `social::Driver`-trait.
- De docs configureren providers via env (globaal) en registreren ze bij het opstarten; ze noemen geen `nonce` en geen handtekeningcontrole van het ID-token (`social-login.md`). Wij hebben **per-tenant config** in de DB nodig (eigen Entra-tenant of eigen OIDC-issuer). Of die op `social::Driver` past of een eigen OIDC-client wordt, beslissen we voor de bouw (#45); `nonce`, JWKS en `iss` controleren we hoe dan ook zelf.
- **Besluit: eerst het e-mailadres, dan de uitgever of een passkey (eigenaar, 2026-12-14).** Het inlogscherm vraagt alleen het e-mailadres, zoals claude.ai, zonder rij knoppen. Is voor het domein van het adres een uitgever van de vereniging ingesteld (Congressus, Entra, Google Workspace of een eigen IdP zoals Okta, Keycloak of Authentik via de generieke OIDC-driver: issuer-URL + discovery, client-id/secret per tenant), dan gaat de gebruiker daarheen. Zonder uitgever logt de gebruiker in met een **passkey** (WebAuthn met gebruikersverificatie; ASVS 5.0 V6.3 noemt "device-bound passkeys" als hardwarematige factor voor niveau 3, 6.3.3). Zo meldt de eerste penningmeester zich aan voordat er een uitgever is: e-mailadres bevestigen via een link, passkey aanmaken, herstelcodes bewaren.
  - Geen wachtwoorden en geen SAML. Inloggen met een link of code per e-mail kan niet: ASVS 5.0 6.3.6 (niveau 3) verbiedt e-mail als inlogfactor, want wie de mailbox overneemt, heeft dan de boekhouding. Een e-mail bevestigt alleen een adres of brengt een uitnodiging. TOTP is nooit de enige inlog en nooit de tweede factor voor een rol met de hele boekhouding.
  - OpenCash registreert zelf geen Google- of Microsoft-app voor iedereen (eigenaar, 2026-12-14); Google en Entra zijn alleen de eigen uitgever van een vereniging, die de vereniging zelf registreert. Ondersteunt een computer geen passkey, dan is de telefoon de sleutel (een QR-code scannen, WebAuthn over meerdere apparaten) of een fysieke beveiligingssleutel. Een kwijt apparaat: zie herstel hieronder.
  - **Herstel van een account (eigenaar, 2026-12-15).** Bij het aanmaken van de eerste passkey krijgt de gebruiker herstelcodes, en OpenCash raadt sterk een tweede passkey of beveiligingssleutel aan. Herstel vraagt twee methoden (NIST SP 800-63B-4 §4.2.2.2; ASVS 5.0 6.4.4):
    - een eigen herstelcode plus een code per e-mail of een inlog via de uitgever van de vereniging: direct, zonder wachttijd;
    - met hulp van een bestuurslid, dat opnieuw inlogt en een eenmalige code geeft die de gebruiker met een tweede methode combineert: 24 uur wachttijd, waarin de rest van het bestuur een melding krijgt en het herstel kan stoppen. Het bestuurslid ziet de nieuwe inlog nooit (6.4.6).
    - Een herstelcontact buiten het bestuur mag.
    - Het OpenCash-team geeft nooit toegang; een nieuw bestuur neemt over via de claim in 4.3.
  - Het antwoord op een e-mailadres verraadt niet of er een account bestaat (ASVS 5.0 6.3.8).
  - **Eigen inloglink per vereniging (eigenaar, 2026-12-15).** De meeste studenten hebben een gmail- of universiteitsadres, dat niet naar een uitgever routeert. Daarom krijgt elke vereniging een eigen inlogadres (zoals `opencash.nl/v/<naam>`) dat direct naar haar uitgever gaat, of naar de passkey als ze er geen heeft; de uitnodigingsmail gebruikt die link. De link verraadt alleen dat die vereniging OpenCash gebruikt, wat de vereniging zelf deelt.
- **Eén account per vereniging (eigenaar, 2026-12-15).** Wie bij twee verenigingen hoort, heeft twee accounts. Een browsersessie kan meerdere combinaties van vereniging en account bevatten, elk met een eigen inlogtijd, factoren en timeouts. De wissel kiest alleen een combinatie die al is ingelogd, en opent nooit een vereniging op de inlog van een andere. De server leidt de vereniging en het lidmaatschap bij elk verzoek opnieuw af (ASVS 5.0 6.8.1, 8.4.1; OWASP Multi-Tenant Application Security Cheat Sheet §1; NIST SP 800-63C-4 §3.8.1). Hoeveel sessies tegelijk mogen en hoe iemand één of alle combinaties uitlogt, wordt vastgelegd bij #66 (ASVS 5.0 7.1.2, 7.4.1).
- Koppelen gaat op uitgever plus `sub`, nooit alleen op e-mailadres (ASVS 5.0 6.8.1). Een vereniging laat een domein alleen naar haar uitgever routeren als ze het met een DNS-TXT-record bewijst; publieke maildomeinen (gmail.com, outlook.com) en een domein dat al een andere vereniging bewees, routeren niet.
- **Inloggen met Congressus (eigenaar, 2026-12-14).** Congressus is een OAuth2- en OpenID Connect-provider. Elke website van een vereniging is een eigen uitgever; de discovery-URL is `https://<website van de vereniging>/.well-known/openid-configuration` (Congressus-kennisbank <https://support.congressus.nl/nl/articles/18356268>; de nummers hieronder zijn artikelen in die kennisbank). Een vereniging die Congressus gebruikt, kan die als haar OIDC-uitgever voor iedereen koppelen: bestuur, penningmeester, kascommissie en leden loggen dan in met hun verenigingsaccount, zonder nieuw account.
  - **Hoeveel verenigingen Congressus gebruiken (onderzoek 2026-12-14):** van 401 bereikbare websites van verenigingen draaien er minstens 110 op Congressus (27%); in Groningen 52 van 115 (45%), bij Groningse studieverenigingen 29 van 54 (54%), in Enschede 10 van 14, elders 0 tot 24%. Een ondergrens: wie Congressus alleen achter een niet-gelinkt ledenportaal gebruikt, telt niet mee. Congressus is dus de grootste enkele bron, maar niet de enige; inloggen via een eigen Google Workspace, Microsoft Entra of een andere OIDC-uitgever van de vereniging blijft even belangrijk.
  - **De uitgever komt uit het discovery-document.** Alle 100 opgehaalde discovery-documenten van Congressus zijn gelijk op de host na, maar twee verenigingen serveren het document op een andere host dan hun `issuer`. OIDC Discovery 1.0 §4.3 eist dat de `issuer` gelijk is aan de URL waarmee het document is opgehaald en aan de `iss` in elk ID-token. OpenCash haalt het document daarom opnieuw op bij de opgegeven `issuer`, accepteert de koppeling alleen als die exact overeenkomt, en slaat die `issuer` op, niet het adres dat de penningmeester intypte (ook ASVS 5.0 10.5.3). De twee verenigingen met het document op een andere host kunnen pas koppelen als het document bij hun eigen `issuer` staat; OpenCash meldt dat bij het koppelen.
  - **Koppelen:** de vereniging maakt zelf in Congressus Manager een OAuth2-app aan (Instellingen > Apps), van het type vertrouwelijk en op "OpenID Connect", met de redirect-URI van OpenCash, en zet de maximale scopes open die OpenCash vraagt; een nieuwe app mag alleen `openid` (kennisbank 2579968, 2637210). Dynamische registratie bestaat niet. OpenCash gebruikt de authorization code flow met PKCE S256 en controleert ID-tokens met RS256 (kennisbank 2743284, 18356268).
  - **Scopes (AVG art. 5 lid 1 onder c):** OpenCash vraagt `openid email profile`, en `bank` alleen als de vereniging het vooraf invullen van het IBAN aanzet (4.5). Nooit `address`, `phone`, `profile_custom` of `organisations`.
  - **Geen tweede factor uit Congressus:** `acr` en `amr` zijn altijd `urn:c2id:acr:silver` en `["pwd"]` (kennisbank 2743284), en tweestapsverificatie in Congressus geldt alleen voor gebruikers van Congressus Manager (kennisbank 1163422). Daarom vraagt OpenCash zelf een tweede factor van iedereen die de hele boekhouding ziet: penningmeester, bestuur en kascommissie. Die factor is een passkey of een fysieke beveiligingssleutel, nooit een authenticator-app (eigenaar, 2026-12-15; ASVS 5.0 V6.3 en 6.3.3 vragen op niveau 3 een hardwarematige factor, 6.8.4). Bij een andere uitgever vervalt die tweede factor alleen als `amr` een phishing-bestendige of meerfactor-inlog bewijst; anders geldt de laagste sterkte (6.8.4). Wie met een passkey inlogt, heeft geen extra factor nodig.
  - **Gesynchroniseerde passkeys tellen mee (eigenaar, 2026-12-15).** ASVS 5.0 6.3.3 vraagt op niveau 3 een hardwarematige factor en noemt in V6.3 "device-bound passkeys"; een passkey in de iCloud-sleutelhanger of de Google-wachtwoordmanager is gesynchroniseerd en dus niet device-bound. 6.3.3 staat een afwijking toe met "a fully documented rationale and a comprehensive set of mitigating controls". Onderbouwing: bijna elke student heeft alleen een telefoon met een gesynchroniseerde passkey; alleen fysieke sleutels eisen zou penningmeesters terugduwen naar zwakkere routes, terwijl een gesynchroniseerde passkey phishing-bestendig blijft (gebonden aan het domein van OpenCash) en gebruikersverificatie vraagt. Maatregelen:
    - gebruikersverificatie is altijd verplicht (`userVerification: required`), en de vlaggen backup-eligible en backup-state worden per passkey opgeslagen en in de instellingen getoond;
    - een fysieke sleutel of device-bound passkey kan de vereniging als eis aanzetten voor haar penningmeester;
    - een nieuwe passkey, een verwijderde passkey en gebruikte herstelcodes vragen eerst een volledige nieuwe inlog (ASVS 5.0 7.5.1) en leveren een melding op aan de gebruiker en aan de penningmeester (6.3.7);
    - een inlog vanaf een onbekend apparaat of een mislukte tweede factor geeft een melding (6.3.5);
    - elke passkey is in te trekken, ook door een ander bestuurslid bij verlies (6.5.6);
    - sessies van rollen met de hele boekhouding hebben een korte inactiviteitstimeout en een absolute levensduur, met de waarden vastgelegd bij #66 (7.3.1, 7.3.2);
    - elke inlog, factorwijziging en herstelactie staat in het auditlog.
  - **Leden met één factor (eigenaar, 2026-12-15).** Wie alleen met het wachtwoord van Congressus is ingelogd, kan eigen declaraties indienen en lezen en ziet het budgettotaal van de eigen commissie. Alles wat gegevens van een ander of boekingsregels toont, vraagt een passkey, of een `amr` van de uitgever die meer bewijst (`mfa`, `hwk` of `swk`; RFC 8176; ASVS 5.0 6.8.4). Dat geldt dus ook voor een commissie-penningmeester en een raad van advies (4.5). ASVS 5.0 6.3.3 vraagt voor iedereen meer dan één factor; dit is een vastgelegde afwijking. Onderbouwing: een lid bereikt zo alleen eigen gegevens en een totaal, en een verplichte passkey voor één bon per jaar houdt leden weg. Maatregelen:
    - een nieuw IBAN bij een declaratie geeft de penningmeester de waarschuwing "nieuw IBAN"; het lid hoeft daarvoor niet opnieuw in te loggen;
    - het lid krijgt een e-mail bij elke ingediende declaratie;
    - een korte inactiviteitstimeout en een absolute levensduur van de sessie, met de waarden vastgelegd bij #66 (7.3.1, 7.3.2);
    - een limiet op het aantal ingediende declaraties (2.4.1);
    - de `amr` wordt bij elke inlog opgeslagen, en beide inlogroutes staan beschreven met hun sterkte (6.1.3, 6.3.4).
  - **Uitloggen en intrekken:** Congressus heeft een revocation-endpoint maar geen `end_session_endpoint`. Een refresh token werkt niet meer zodra het lid niet meer actief is (kennisbank 2743284); OpenCash controleert dat steeds na de levensduur van het access token (standaard 240 seconden) en beëindigt dan de sessie.
- **Rollen uit Congressus-groepen (eigenaar, 2026-12-14).** De rollen worden in OpenCash vastgelegd; Congressus-groepen zijn een bron van voorstellen. De `groups`-claim gebruikt een slug die de vereniging kan wijzigen, toont alleen gepubliceerde groepen en geeft geen functie of datum (kennisbank 2637210, 1722960); de API geeft per groep een vast id en per lidmaatschap de functie en de start- en einddatum. Daarom:
  - Een groep geeft automatisch alleen de rollen **indiener van declaraties** en **commissielid** (de commissie staat dan al ingevuld bij een declaratie).
  - **Commissie-penningmeester, kascommissie, bestuur en penningmeester** stelt OpenCash voor op grond van een gekoppelde groep; de penningmeester bevestigt (bij de eerste penningmeester het bestuurslid dat de vereniging aanmeldt).
  - De koppeling gaat op het groeps- of map-id uit de API, nooit op de slug of de naam. Een koppeling op een map ("Bestuur") neemt de nieuwe jaargroep ("Bestuur 26/27") mee, en bij de bestuurswissel stelt OpenCash de nieuwe rollen voor (4.9).
  - Een rol vervalt meteen als de penningmeester hem intrekt. Eindigt een gekoppeld lidmaatschap, dan vervalt een automatische rol vanzelf en meldt OpenCash een bevestigde rol de penningmeester dezelfde dag; OpenCash verwerkt de ondertekende webhooks van Congressus en synchroniseert dagelijks. Elke toekenning, bevestiging en intrekking staat in het auditlog.
  - Zonder Congressus werkt hetzelfde model; alle rollen worden dan met de hand toegekend.
- **Congressus-API (eigenaar, 2026-12-14).** Een vereniging kan OpenCash optioneel een API-sleutel van Congressus geven (één sleutel per administratie, rechten via een gebruikersgroep, met een vervaldatum; kennisbank 2781242). Inloggen werkt zonder; met een sleutel komen de koppeling op groeps-id's, de webhooks en het inlezen van verkoopfacturen en betalingen erbij. Bedragen in de API zijn JSON-getallen of hebben in het OpenAPI-document geen type (`SaleInvoice.price_*`, `SaleInvoicePayment.payment_amount`); OpenCash leest ze exact als decimaal, nooit als float, en weigert elke andere vorm.

### 4.5 Commissies (verenigingen)
Besloten: **Tenant (vereniging) → Commissies**.
- Een commissie is een **kostenplaats/dimensie** in hetzelfde grootboek, dus geen aparte administratie. Zo blijft de jaarrekening één geheel.
- Een commissie kan een eigen kas of bankrekening hebben (eigenaar, 2026-12-15). Die rekening is van de vereniging, staat in haar grootboek en is gekoppeld aan de commissie; alle rekeningen blijven van de vereniging.
- **Begroting en budgetten (eigenaar, 2026-12-15).**
  - Per commissie een budget per boekjaar en de stand ten opzichte van het budget. Een budget is netto: kosten, opbrengsten en het verschil.
  - De begroting heeft versies met de datum van de ALV: voorlopig tot de ALV haar vaststelt; daarna kan een herbegroting volgen.
  - Een budget blokkeert nooit. De vereniging stelt de drempels in waarop OpenCash waarschuwt.
  - De begroting heeft een regel "onvoorzien" zonder eigen rekening.
  - Elke regel op een resultaatrekening draagt een commissie, standaard "Algemeen"; op een balansrekening is de commissie optioneel.
  - Binnen een commissie kan de vereniging een laag activiteiten aanzetten (10 van 57 onderzochte verenigingen werken zo).
- **Rollen (eigenaar, 2026-12-14, aangevuld 2026-12-15).** De **penningmeester** is de penningmeester van de vereniging, eindverantwoordelijk voor alles financieel, en importeert bankafschriften, boekt, betaalt en keurt declaraties goed. Het bestuur benoemt de penningmeester in OpenCash en een tweede bestuurslid bevestigt. Elk ander gebruik heet naar zijn rol:
  - **Bestuur:** elk bestuurslid leest de hele boekhouding (BW 2:9 lid 2, 2:48 lid 1). Het bestuur beslist wie mag boeken; standaard is dat alleen de penningmeester, en een vice-penningmeester of assessor kan erbij (6 van 57 onderzochte verenigingen hebben er een). Voorzitter is een titel zonder extra rechten (BW 2:37 lid 7).
  - **Commissie-penningmeester:** per commissie aan te zetten door de vereniging, standaard uit. Ziet het eigen budget, de eigen boekingsregels en wat er over is, nooit de bank, saldi of andere commissies. Dient declaraties in. Boekt niet.
  - **Commissielid:** ziet het budget van de eigen commissie; een instelling per vereniging, standaard aan.
  - **Indieners van declaraties:** wie geld voorschiet, kan een declaratie met bon indienen. De vereniging kiest wie dat mag: commissie-penningmeesters, commissieleden, of alle leden. Een indiener ziet alleen de eigen declaraties en hun status.
  - **Kascommissie:** de ALV benoemt haar (BW 2:48 lid 2); OpenCash legt de benoeming vast met de datum van de ALV, en de penningmeester of het bestuur nodigt de leden uit. De kascommissie leest de hele administratie zolang de benoeming loopt, ook in het lopende boekjaar (14 van 57 onderzochte verenigingen controleren tussentijds), en wijzigt niets. Een bestuurslid kan geen kascommissielid zijn: BW 2:48 lid 2 zegt "geen deel van het bestuur", dus OpenCash weigert die combinatie. Iemand met betaalbevoegdheid in de kascommissie geeft een waarschuwing.
  - **Raad van advies of raad van financiën:** een optionele rol die alleen leest (27 van 57 onderzochte verenigingen hebben zo'n orgaan).
  - Niemand geeft een ander meer rechten dan hij zelf heeft.
- **Declaraties (eigenaar, 2026-12-15):** de penningmeester keurt goed, betaalt en boekt; de commissie-penningmeester keurt niet goed.
  - Een declaratie van de penningmeester zelf keurt een tweede persoon goed die de vereniging aanwijst.
  - Een termijn voor het indienen en de koppeling aan het budget geven een waarschuwing; een late declaratie kan met een reden worden aangenomen.
  - Elke regel heeft een soort: "aankoop voor de vereniging" of "eigen kosten (reiskosten)". Alleen eigen kosten tellen mee voor de grenzen van de vrijwilligersregeling (6.1).
  - Een bon volgt de bewaartermijn van 4.11. Van een afgewezen declaratie worden de bon en het IBAN 12 maanden na de afwijzing verwijderd; de beslissing blijft 7 jaar.
- Elke gebruiker logt in via de OIDC-uitgever van de vereniging (bijvoorbeeld Congressus) of met een passkey (4.4); toegang via een link zonder account is er niet.
- **Declaraties naast Congressus (eigenaar, 2026-12-14).** Congressus heeft geen declaratiemodule: het regelt alleen wat de vereniging ontvangt (facturen, incasso, betalingen), en de API heeft geen endpoints voor declaraties, crediteuren, grootboekrekeningen of kostenplaatsen. OpenCash vult dat aan. Wie met Congressus inlogt, krijgt naam en e-mail vooraf ingevuld, en de commissie als het lid in een gekoppelde groep zit. Het IBAN en de BIC komen uit Congressus als de vereniging dat aanzet (een instelling, standaard aan); het lid bevestigt ze. Congressus geeft geen tenaamstelling, dus het lid vult die zelf in of bevestigt de voorgestelde naam, en een IBAN uit Congressus kan verouderd zijn (kennisbank 4449174).
- **Declaratieportaal (eigenaar, 2026-12-14).** Een indiener vult in: de bon of factuur (foto of PDF, verplicht), datum van de uitgave, bedrag, eventueel het btw-bedrag van de bon, de reden of het doel, de commissie, en het IBAN met de tenaamstelling voor de terugbetaling, plus een verklaring dat de kosten voor de vereniging zijn gemaakt. De bon is het bewijsstuk; OpenCash bewaart hem volgens 4.11. Wil de vereniging btw aftrekken, dan moet de bon een factuur zijn: tot en met € 100 volstaat een vereenvoudigde factuur met datum, leverancier, omschrijving en btw-bedrag (Wet OB 1968 art. 34d lid 1 onder a, art. 35a lid 2); daarboven moet de factuur op naam en adres van de vereniging staan (art. 35a lid 1). OpenCash waarschuwt als iets daarvan ontbreekt, en boekt de btw dan als kosten. Het IBAN is een persoonsgegeven: alleen de penningmeester en de kascommissie zien het (BW 2:48 lid 2: het bestuur stelt "de boeken, bescheiden en andere gegevensdragers" beschikbaar), het staat versleuteld, en het wordt opnieuw gebruikt alleen als de indiener dat kiest. De penningmeester keurt goed of af, met een reden.
- **Uitbetalen:** de penningmeester kiest in de instellingen of OpenCash van goedgekeurde declaraties een SEPA-betaalbestand (pain.001) maakt om bij de bank te uploaden, of dat de penningmeester zelf betaalt. In beide gevallen sluit het bankafschrift de declaratie daarna af.
- **Boeken van een declaratie:** bij goedkeuring stelt OpenCash voor: kosten (rekening naar aard, met de commissie als dimensie) en eventueel te vorderen btw, aan Nog te betalen declaraties. De bankregel van de terugbetaling boekt Nog te betalen declaraties aan Bank.

### 4.6 Regels van Belastingdienst en andere instanties ("rules as code")
- Bronnen per regel staan in `docs/rules-as-code.md`: de Wet OB 1968 en de Wet Vpb 1969 met hun uitvoeringsregels, de AWR, BW Boek 2, de pagina's en ODB-specificaties van de Belastingdienst, en de Nederlandse Taxonomie (XBRL) voor de opbouw van de rapporten. RJ 640 wordt niet aangeschaft en niet geciteerd.
- Aanpak: de regels als versiebeheerde data (YAML/JSON per jaar) en een **build-time codegen** naar Rust-types en validaties. Elke regel krijgt een bronverwijzing en een geldigheidsperiode.

### 4.7 BTW-status van de vereniging
- De eigenaar wil dat de vereniging aangeeft of ze btw-aangifte doet. Zonder btw-nummer is dat meestal niet zo, maar een vereniging kan btw verschuldigd zijn voordat de Belastingdienst haar registreert (zie hieronder).
- Voorstel: vragen bij de **onboarding**, met "Nee / weet ik niet" als veilige standaard, en later aanpasbaar in de **instellingen**. Verenigingen worden vaak pas later BTW-plichtig, bijvoorbeeld door een kantine of sponsoring. Een wijziging krijgt een ingangsdatum, zodat oude boekingen kloppen.
- Het is meer dan ja/nee:
  - KOR: wel geregistreerd, maar geen aangifte.
  - Btw-id en omzetbelastingnummer zijn verschillende nummers.
  - Aangifteperiode: kwartaal of maand (Uitvoeringsregeling AWR 1994 art. 25 lid 1; bij een gebroken boekjaar boekjaarkwartalen, lid 2). Een jaaraangifte staat voor een vereniging nooit open: die is alleen voor natuurlijke personen en samenwerkingsverbanden van natuurlijke personen (Belastingdienst, "Over welk tijdvak moet ik btw-aangifte doen").
  - Een vereniging is ondernemer door wat ze doet, niet door een inschrijving (Wet OB art. 7). Ze kan dus btw-plichtig zijn zonder btw-nummer.
  - Gedeeltelijke vrijstelling.
- **VPB-plicht staat los van de BTW.** Geen BTW-nummer betekent niet dat er geen enkele aangifte is.
- **Het btw-id controleren via VIES (eigenaar, 2026-12-15).** OpenCash vraagt de REST-dienst van VIES met `POST /check-vat-number` (`countryCode`, `vatNumber`), zoals het gepubliceerde contract "Vies on-the-Web Endpoint" 1.0.0 beschrijft (cache, `docs/specs/vies/PROVENANCE.md`). Tests gebruiken `POST /check-vat-test-service`. De kortere `GET /ms/<land>/vat/<nummer>` die de VIES-website gebruikt, werkt ook (live gecontroleerd op 2026-12-15), maar staat niet in het contract en heeft andere veldnamen (`isValid` in plaats van `valid`); OpenCash gebruikt hem daarom niet. Geeft VIES geen antwoord of een fout, zoals een lidstaat die tijdelijk onbereikbaar is, dan toont OpenCash "VIES is niet bereikbaar" en nooit "ongeldig".
- **Andere pakketten** (`docs/research/btw-onboarding.md`): bijna allemaal regelen ze de BTW in de instellingen, niet bij de aanmelding. Alleen Davilex vraagt het in de wizard. AFAS is het duidelijkste model: btw-plichtig of vrijgesteld, met een reden (KOR of vrijgestelde activiteiten). BTW-functies blijven verborgen tot de status btw-plichtig is.
- **Besloten (eigenaar, 2026-12-14):**
  - Bij de aanmelding één optionele vraag ("Doet jullie vereniging btw-aangifte? Ja / Nee / Weet ik niet"), die de aanmelding niet blokkeert.
  - In de instellingen een status met ingangsdatum, nooit binnen een btw-tijdvak dat de penningmeester in OpenCash als aangegeven heeft gemarkeerd. Zo'n tijdvak neemt geen nieuwe boekingen met een btw-code meer aan; een correctie gaat in een later tijdvak (suppletie).
  - De VIES-controle geeft een waarschuwing, maar blokkeert niet.
- **Besloten (eigenaar, 2026-12-15):**
  - Het omzetbelastingnummer (met de elfproef) en het btw-id (met de VIES-waarschuwing) zijn optioneel en staan in de instellingen.
  - Elke inkoopregel krijgt een bestemming: belast, vrijgesteld of gemengd, standaard belast (#81). Een pro-rata-aftrek voor gemengd gebruik volgt na #82.
  - Een btw-correctie tot € 1.000 gaat mee in de volgende aangifte; daarboven maakt OpenCash het overzicht voor een suppletie binnen 8 weken (#79).
  - Een vereniging zonder btw-plicht krijgt een waarschuwing bij sponsoring met tegenprestatie, baromzet of kaartverkoop boven de drempels.
  - De vraag naar de vpb staat in de instellingen. OpenCash wijst op opbrengsten die op een onderneming lijken (Wet Vpb 1969 art. 2 lid 8).
  - OpenCash maakt voorlopig geen verkoopfacturen met btw: Congressus maakt ze.

### 4.8 Rekeningschema op RGS (eigenaar, 2026-12-14)

- Elke grootboekrekening van een vereniging draagt een code uit het Referentie Grootboekschema (RGS). De rapporten voor de jaarrekening en de VPB draaien op die code (en de bovenliggende codes), nooit op het nummer of de naam. De vereniging kiest zelf nummer, naam en vertaling. RGS staat eigen nummering en omschrijvingen toe, zolang de referentiecode zelf niet verandert (referentiegrootboekschema.nl, "Opbouw RGS").
- **Rekeningnummers (eigenaar, 2026-12-14).** Naast de RGS-code heeft elke rekening een verplicht nummer in het decimale rekeningstelsel (het "stelsel Bakker": het eerste cijfer is de rubriek). Dat nummer ziet en typt de penningmeester; de RGS-code stuurt de rapporten. Geen wet of norm schrijft nummers voor (BW 2:10 lid 1, AWR art. 52), en RGS zegt: "ondernemers mogen ook een eigen nummering aanhouden" (referentiegrootboekschema.nl, "Opbouw RGS"). Alle gangbare pakketten werken zo.
  - Alleen cijfers, opgeslagen als tekst zodat de voorloopnul van rubriek 0 blijft. Elke vereniging kiest één lengte, 4, 5 of 6 cijfers (standaard 4, zoals in vrijwel elk schema voor verenigingen), en elk nummer in die administratie heeft die lengte, zodat rubriek en volgorde kloppen. Een andere lengte kiezen nummert alles om door rechts nullen toe te voegen (4210 wordt 421000). Geen punten (8000.10); een verdere splitsing krijgt een nummer in de ruimte ertussen.
  - Uniek per vereniging, ook voor uitgezette rekeningen. Boekingen verwijzen naar de rekening zelf, nooit naar het nummer, dus een nummer wijzigen mag, ook na een afgesloten boekjaar, en komt in het auditlog.
  - Het RGS-referentienummer (zoals 1003000) is nooit het rekeningnummer: RGS nummert dat om bij een nieuwe versie.
  - Past het eerste cijfer niet bij de RGS-code (een balanscode met een nummer in 4 tot 9, of andersom), dan waarschuwt OpenCash; het weigert niet, want de rubrieken zijn een gewoonte zonder norm.
  - De standaardlijst volgt de rubrieken: 0 vaste activa en eigen vermogen, 1 kas, bank, vorderingen en schulden, 2 tussenrekeningen (het Mollie-saldo, kruisposten, vraagposten), 3 voorraad, 4 alle kosten, 7 alleen inkoopwaarde van wat de vereniging verkoopt (bar, merchandise, boeken), 8 opbrengsten (contributie, subsidies, sponsoring, deelnemersbijdragen, bar), 9 financiële posten en vpb. Groepen per honderd, rekeningen per tien. Activiteitskosten staan in 4 naar hun aard, met de commissie als dimensie (pakketten voor verenigingen en RGS MKB gebruiken 7 voor inkoopwaarde; GBNED, "Voorstel Boekingsdimensies in RGS MKB").
  - **Een bestaand schema importeren:** de nummers van de vereniging blijven, OpenCash stelt per rekening een RGS-code voor en de penningmeester bevestigt; op een rekening zonder RGS-code kan niet geboekt worden. Een rekening per commissie (zoals 4210 Kosten Acie) koppelt OpenCash aan een rekening naar aard plus de commissie als dimensie; de penningmeester bevestigt elke koppeling. Bij een overstap aan het begin van een boekjaar gaan alleen de beginbalansen mee. Bij een overstap midden in het jaar krijgen de ingelezen regels de commissie en de RGS-code van de koppeling, en blijft de oude rekening alleen bestaan voor die historie, uitgezet voor nieuwe boekingen. De koppeltabel blijft bewaard voor vergelijkingen met vorige jaren.
- Een nieuwe vereniging start met een standaardlijst voor studie- en studentenverenigingen (eigenaar, 2026-12-15): 85 rekeningen, waarvan 72 aan staan en 13 met één klik aan te zetten zijn, gekozen na onderzoek van de jaarverslagen van 11 verenigingen. De lijst staat in `docs/research/default-chart-of-accounts.md`, met de rijen als data in `default-chart-of-accounts.csv`. Aan: onder meer Contributies bond en koepel (4450) en Rente bank en spaarrekening (9000, `WFbeRlmRlm`, negatieve rente op de omslagcode `WFbeOrlRkb`). Uit: depositorekening en de rente daarop, waarborgsommen, rekening-courant bestuursleden, kosten kascommissie, KvK en leges, vrijwilligersvergoedingen (`WBedOvpOvb`; RGS heeft geen code voor vrijwilligers, #92). De rekeningen voor boeken gaan aan als de vereniging boekverkoop aanzet. Er is geen aparte barkas. Elke rij is gecontroleerd tegen het RGS 3.9-werkboek met `scripts/rgs/check-default-chart.py`. RGS 3.9 heeft geen selectie voor verenigingen; de lijst is ons eigen ontwerp. Bijzondere baten en lasten krijgen geen rekening, omdat RGS er geen code voor heeft.
- De penningmeester past het schema aan: elke andere RGS-rekening aanzetten uit de volledige lijst, eigen rekeningen toevoegen onder een RGS-code, hernoemen, vertalen en uitzetten. Rekeningen voor btw, voorraad en vpb verschijnen alleen als de status van de vereniging erom vraagt.
- Wat niet mag: een rekening verwijderen waarop ooit geboekt is (wel uitzetten bij saldo nul), de RGS-code van een afgesloten boekjaar wijzigen, en samenvoegen anders dan met een overboeking. De RGS-code hoort bij de rekening per boekjaar: een nieuwe code (door een eigen keuze of een nieuwe RGS-versie, zie hieronder) geldt alleen voor open boekjaren, en de rapporten van een afgesloten boekjaar blijven op de code van dat jaar. Geboekte posten veranderen nooit.
- Commissies blijven een dimensie op de boekingsregel, geen eigen rekeningen; een eigen kas of bankrekening van een commissie (4.5) is een rekening van de vereniging die aan de commissie gekoppeld is.
- Een bedrag in vreemde valuta wordt in euro geboekt, met de koers en de bron van die koers.
- **Reserves en voorzieningen (eigenaar, 2026-12-15).**
  - Een reservering waartoe het bestuur of de ALV besluit, is een bestemmingsreserve en hoort bij het eigen vermogen (BW 2:373 lid 1). Ze staat in de begroting en de jaarcijfers als resultaatbestemming onder het resultaat, nooit als kostenregel. Een echte verplichting aan een derde is een schuld.
  - Standaard aan: 0510 Bestemmingsreserve lustrum en 0520 Bestemmingsreserve overig (`BEivBerBer`). Een ondergrens voor de buffer (een aantal maanden kosten of een bedrag) is een instelling op de algemene reserve, met een waarschuwing. Met één klik aan: 0530 Continuïteitsreserve (`BEivOvrCor`) en 0540 Bestemmingsfonds (`BEivBefBef`).
  - Optioneel: 0600 Voorziening groot onderhoud (`BVrzOvzVvg`) met de dotatie op 4710 (BW 2:374 lid 1, tweede zin). Een lustrum is nooit een voorziening.
  - Titel 9 van BW Boek 2 geldt voor een vereniging alleen onder BW 2:360 lid 3; de andere verenigingen leggen rekening af onder BW 2:48 lid 1, en OpenCash volgt 2:373 en 2:374 voor hen naar analogie.
- De btw-rubriek komt van een btw-code per boekingsregel, niet van de rekening: één rekening (zoals contributie) kan belaste en vrijgestelde omzet dragen.
- Voor de vpb is een vereniging alleen belastingplichtig voor zover zij een onderneming drijft (Wet Vpb 1969 art. 2 lid 8). Of een post bij de onderneming hoort, is een standaard per rekening die per boekingsregel aan te passen is.
- Elk boekjaar legt vast welke RGS-versie geldt. Bij een nieuwe versie stelt OpenCash de overstap voor het volgende boekjaar voor en bevestigt de penningmeester die.
- De baten en lasten volgen de categoriale indeling: de `W`-codes van RGS naar hun aard (zoals `WOmz`, `WOvb`, `WKpr`, `WPer`, `WAfs`, `WBed`, `WFbe`); RJ 640 wordt niet aangeschaft.
- RGS 3.9 heeft geen selectie voor verenigingen, en codes als contributie, donaties, sponsoring, subsidies en bestemmingsreserves staan niet in de MKB-selectie. OpenCash laadt daarom het volledige RGS-schema.

### 4.9 Boekjaar en bestuursperiodes (eigenaar, 2026-12-14)

- De statuten wijzen het boekjaar aan; zonder zo'n bepaling is het het kalenderjaar (BW 2:10a). OpenCash gaat nergens van uit (eigenaar, 2026-12-15): de aanmelding vraagt de begindatum, elke datum mag, en het veld begint leeg met een hint. In de statuten en notulen van 57 verenigingen viel bij 37 van de 39 bekende boekjaren het boekjaar niet samen met het kalenderjaar; 19 begonnen in september.
- Een boekjaar duurt twaalf maanden. Een korter of langer boekjaar is er alleen als eerste boekjaar van een nieuwe vereniging (vanaf de oprichtingsdatum) of als overgangsjaar bij een wijziging van de statuten; OpenCash legt de oprichtings- of statutendatum vast. Het bestuur maakt binnen zes maanden na afloop van het boekjaar de balans en de staat van baten en lasten (BW 2:10 lid 2). Voor de vpb geldt het boekjaar als jaar (Wet Vpb 1969 art. 7 lid 4).
- Een halfjaarlijks bestuur verandert het boekjaar niet. Een **bestuursperiode** is een eigen periode met een eigen overzicht en een overdrachtsrapport (stand van de rekeningen, open declaraties, open posten, budgetten per commissie) bij de wissel van bestuur. Ze kan over twee boekjaren lopen (eigenaar, 2026-12-15; bij 3 van de 57 onderzochte verenigingen is dat zo).
- **Het oude en het nieuwe bestuur (eigenaar, 2026-12-15).**
  - Het oude bestuur houdt leestoegang tot de eigen periode en kan late bonnen en declaraties indienen, maar niet boeken. Het huidige bestuur haalt die toegang weg wanneer het wil; na een vastgelegde décharge vraagt OpenCash of de toegang nog nodig is.
  - Een kandidaat-penningmeester mag lezen vanaf de ALV waarop hij kandidaat is gesteld.
- **De wisselchecklist (eigenaar, 2026-12-15).** Bij een bestuurswissel toont OpenCash een checklist. Mensen vinken af, niets sluit vanzelf, en het bestuur voegt punten toe of haalt ze weg. OpenCash noemt geen banken bij naam en houdt geen register bij van wie internetbankieren of een bankpas heeft. De instellingen van de vereniging leggen vast of ze volledige of beperkte rechtsbevoegdheid heeft, of ze een onderneming heeft ingeschreven en of ze een alcoholvergunning heeft; de checklist toont alleen wat van toepassing is. Dat staat in de instellingen, niet in de aanmelding. De standaardpunten, in deze volgorde:
  1. KvK: de bestuurders binnen een week bijwerken, eerst de nieuwe erin, dan de oude eruit (Handelsregisterwet 2007 art. 18 lid 1, art. 20 lid 2; Handelsregisterbesluit 2008 art. 28).
  2. UBO-register binnen een week. Voor een vereniging zijn de bestuurders pseudo-UBO's (Uitvoeringsbesluit Wwft 2018 art. 3 lid 1 onder c onder 2° en lid 6). Een vertrekkende bestuurder gaat eerst uit als UBO en dan als bestuurder; een nieuwe komt eerst in als bestuurder en dan als UBO (Handelsregisterwet 2007 art. 15a, 19, 20 lid 2). Alleen voor een vereniging met volledige rechtsbevoegdheid, of een informele vereniging met een ingeschreven onderneming (art. 6, 15a lid 1). Het register is niet meer openbaar sinds HvJ EU C-37/20 en C-601/20 (22 november 2022).
  3. Bank, na de KvK: de nieuwe tekenbevoegden identificeren zich en tekenen, en de passen van de oude bestuurders worden geblokkeerd. Dat duurt ongeveer 30 dagen; regel een overbrugging.
  4. eHerkenning (EH3) en machtigingen, na de KvK; trek de machtigingen van vertrekkende bestuurders in.
  5. Alcoholvergunning, alleen als de vereniging er een heeft: zet de nieuwe leidinggevenden op het aanhangsel voordat de oude vertrekken. Een paracommerciële rechtspersoon heeft er minstens twee die aan art. 8 voldoen (21 jaar of ouder, Verklaring Sociale Hygiëne; Alcoholwet art. 1, 8 lid 5, 9, 24 lid 2, 29 lid 2, 30a, 31). De wet noemt geen termijn.
  6. Beheerders en tweede factor bij Mollie en Congressus; de rollen in OpenCash, de nieuwe kascommissie en de toegang van het oude bestuur.
  7. Contracten, verzekeringen en de contactpersoon voor subsidies (universiteit, gemeente).
  8. Het adres van de vereniging, als dat op naam van een oud-bestuurder staat.
  9. Overdracht: wachtwoorden, sleutels en het overdrachtsdocument; het bestuursverslag als de wissel binnen zes maanden na het boekjaar valt (BW 2:48 lid 1).
- **De jaarstukken (eigenaar, 2026-12-15).** OpenCash herinnert aan de termijn: binnen zes maanden na het boekjaar (BW 2:48 lid 1), of de termijn uit de statuten. Een verlenging door de ALV wordt vastgelegd en blokkeert niets. OpenCash maakt afdrukbare jaarstukken om te tekenen: de balans, de staat van baten en lasten met toelichting, een opzet voor het bestuursverslag, en optioneel het verslag van de kascommissie. De bestuurders tekenen de balans en de staat op papier (BW 2:10 lid 2, 2:48 lid 1) en bewaren dat getekende stuk zelf: BW 2:10 lid 4 en AWR art. 52 lid 5 sluiten juist die twee uit van overbrengen naar een andere gegevensdrager, dus de export vervangt het papier nooit.
- De btw-tijdvakken volgen het kalenderjaar; bij een boekjaar van twaalf maanden dat niet met het kalenderjaar samenvalt, gelden boekjaarkwartalen en -maanden (Uitvoeringsregeling AWR 1994 art. 25 lid 2). OpenCash toont de cijfers per tijdvak dat voor de vereniging geldt.

### 4.10 Bijlagen en documentarchief (eigenaar, 2026-12-14)

- Elke bon, factuur, declaratie en elk bankafschrift komt in één archief per vereniging, te doorzoeken en te filteren op datum, bedrag, tegenpartij, commissie, boekjaar en status (gekoppeld aan een boeking of nog niet).
- PDF's en foto's zijn in de browser te bekijken naast de boeking, zonder te downloaden.
- Een postvak "Nog te koppelen" toont documenten zonder boeking; OpenCash stelt een koppeling voor met een bankregel op bedrag en datum.
- Een document dat bij een geboekte post hoort, is niet te verwijderen voor zijn bewaardatum (4.11). Documenten staan versleuteld onder de sleutel van de vereniging.
- **Foto's van bonnen (eigenaar, 2026-12-15).** Bij de upload codeert OpenCash een foto opnieuw, van ongeveer 2 tot 4 MB naar ongeveer 400 KB, zodat de bon leesbaar blijft. Een PDF of e-factuur wordt nooit opnieuw gecodeerd: die moet een "juiste en volledige weergave" blijven (BW 2:10 lid 4, AWR art. 52 lid 5).
- Tekstherkenning (bedrag, datum en leverancier van een bon aflezen) draait alleen op onze eigen servers; een document gaat nooit naar een externe dienst.

### 4.11 Bewaren, vertrek en export (eigenaar, 2026-12-15)

De bewaarplicht (BW 2:10 lid 3, AWR art. 52 lid 4, Wet OB 1968 art. 34a) rust op de vereniging. OpenCash is verwerker en verwijdert of geeft terug aan het einde van de dienst (AVG art. 28 lid 3 onder g). OpenCash houdt een eigen bewaarschema aan, zodat een actieve vereniging haar plicht in OpenCash kan nakomen, en bewaart niets voor een vereniging die vertrekt.

- **Een actieve vereniging:** elk boekjaar blijft 7 jaar na het einde ervan bewaard, daarna nog 1 jaar alleen als export, en wordt dan verwijderd, telkens aan het einde van het boekjaar van de vereniging. Het hele bestuur krijgt 3 maanden, 1 maand en 1 week vooraf een melding. Er is geen instelling om 5 jaar langer te bewaren voor een naheffing.
- **Documenten die nog actueel zijn, blijven langer.** De bewaardatum van een document is de laatste van: het einde van het boekjaar plus 7 jaar; het einde van het boekjaar waarin het gekoppelde item (een vast actief, een contract, een open vordering of schuld) afliep, plus 7 jaar; en voor een onroerende zaak van een btw-ondernemer het einde van het jaar van ingebruikname plus 9 jaar (Wet OB 1968 art. 34a). Daarna volgt het exportjaar. De termijn begint pas als een stuk niet meer actueel is (Belastingdienst, "Hoelang moet u gegevens bewaren?", gevendord als `docs/specs/belastingdienst/pages/administratie-bewaren.html`).
- **Vertrekken:** 30 dagen alleen-lezen met download, dan verwijdert OpenCash de administratie en vernietigt de sleutel van de vereniging; de sleutel gaat eerst. De back-ups, ook die van OpenBao, zijn binnen 35 dagen na het verwijderen verlopen; tot dan zijn de versleutelde velden erin zonder de sleutel onleesbaar, maar bedragen, datums en id's niet (4.1; eigenaar, 2026-12-15). Het bestuur bevestigt bij het vertrek dat de vereniging de bewaarplicht zelf draagt.
- **Bewaarbevel (legal hold; eigenaar, 2026-12-15).** Een vordering of bevel om gegevens te bewaren zet een blokkade op die ene vereniging. Zolang die geldt, verwijdert OpenCash niets van haar en vernietigt het haar sleutel niet, ook niet bij vertrek, afwijzing of het bewaarschema. Een vordering naar Nederlands recht geldt hoogstens 90 dagen en is één keer met 90 dagen te verlengen (Sv 126ni lid 1 en 5). Een Europees bewaringsbevel geldt 60 dagen, met 30 dagen te verlengen, en langer zodra een verstrekkingsverzoek is bevestigd (Verordening (EU) 2023/1543 art. 11 lid 1 en 2); ook een verstrekkingsbevel vraagt eerst bewaren (art. 10 lid 1). Daarna loopt het schema verder (4.14, #104).
- **Opgeheven volgens de KvK:** als bij vertrek, maar met 90 dagen, zodat de bewaarder (BW 2:24) de export kan ophalen.
- **Inactief:** als geen enkele rolhouder inlogt (verkeer van koppelingen telt niet), stuurt OpenCash na 12 en na 18 maanden een melding aan alle rolhouders van bestuur, penningmeester en kascommissie en aan het rol-adres van de vereniging (4.3). Na 24 maanden is de administratie slapend: alleen-lezen, koppelingen uit, en elk jaar een melding. Het bewaarschema loopt gewoon door; inactiviteit leidt nooit tot eerder verwijderen. De kosten zijn klein: Hetzner Object Storage kost € 6,49 per maand met 1 TB, ongeveer € 0,37 per vereniging per jaar na het opnieuw coderen van foto's (schatting).
- **Na verwijderen blijft niets over,** ook geen totalen: een totaal per commissie kan een persoonsgegeven zijn (AVG art. 4 punt 1, overweging 26). Vergelijken met vorige jaren gaat via de vergelijkende cijfers (4.12) en een CSV met totalen in de export.
- **Een opdracht om eerder te verwijderen (eigenaar, 2026-12-15).** Vraagt een vereniging om geboekte administratie voor de bewaardatum te verwijderen, dan weigert OpenCash dat met uitleg. Eerder weg kan alleen via vertrek. Of een verwerker dat mag weigeren, is een vraag voor de jurist (7).
- **Hersteltest (eigenaar, 2026-12-15).** Elke maand zet een geplande taak een back-up terug in een tijdelijke database en controleert die. Elk kwartaal doet een mens een hersteloefening, en elk jaar is er een beveiligingscontrole (AVG art. 32 lid 1 onder c en d; #120).
- **De export per boekjaar** is een ZIP met:
  - `LEESMIJ` in het Nederlands en het Engels;
  - een XAF 4.0-bestand (ODB-pakket 4.0.3; vanaf 2027-01-01 accepteert de Belastingdienst alleen 4.0), met per `ledgerAccount` de `RGScode`, een gevulde `RGSVersion`, de commissie in `trLine/cost`, en `fiscalYear` als `EEJJ` of `EEJJ-EEJJ`. Een overgangsboekjaar over drie kalenderjaren past daar niet in en is in XAF niet te schrijven;
  - CSV-tabellen: rekeningen, beginbalans, boekingsregels, relaties, btw-codes, commissies met budgetten, perioden, bestuursperiodes, de RGS-koppeling en het auditlog;
  - de rapporten als PDF, de originele documenten met hun `docRef` als naam, de originele bankbestanden, een `index.csv`, en een `MANIFEST.sha256` met een ML-DSA-handtekening (4.2).
- **Persoonsgegevens in de export:** namen wel; adressen en IBAN's van particulieren niet. Hetzelfde geldt voor wat de kascommissie of een accountant te zien krijgt.
- **Wie exporteert:** de penningmeester en de andere bestuursleden. Elke export staat in het auditlog.
- **Overstappen naar OpenCash:** een XAF-bestand inlezen voor de beginbalans en het rekeningschema.

### 4.12 Boeken, afsluiten en jaareinde (eigenaar, 2026-12-15)

- **Voorstellen en automatisch boeken.** Bankregels zijn altijd een voorstel. Een Mollie-settlement wordt één voorstel dat de penningmeester met één klik bevestigt; volledig automatisch is een instelling, standaard uit (5.1). Congressus-facturen zijn voorstellen tot Congressus een definitieve status documenteert. Een automatische boeking legt vast: "OpenCash automatisch", de regel die boekte en wie die regel aanzette (AWR art. 52 lid 6).
- **Twee sloten, geen maandafsluiting.** Het btw-tijdvak sluit alleen boekingen met een btw-code (4.7). Het boekjaar is open, afgesloten of vastgesteld. Tot de ALV het vaststelt, kan de penningmeester een afgesloten boekjaar met een reden heropenen, en krijgt het bestuur een melding; na de vaststelling door de ALV is het definitief.
- **Correcties** zijn nieuwe boekingen. Een correctie op vorig jaar gaat standaard naar het resultaat, of naar de reserve als de penningmeester dat kiest.
- **Een gat tussen twee bankafschriften** geeft een waarschuwing; afsluiten kan met een reden.
- **De jaareindechecklist** geeft alleen waarschuwingen: kasopname, voorraadtelling als er voorraad is, open debiteuren, overlopende posten en afschrijvingen.
- **Beginbalans en overstap in het jaar:** de vereniging leest de beginbalans in (4.11), en de kascommissie kan die controleren.
- **Vaste activa:** de activeringsgrens en de afschrijvingstermijn zijn instellingen per vereniging; een register van vaste activa volgt in #87.
- **Vergelijkende cijfers:** elke jaarrekening en elk rapport toont de cijfers van vorig jaar (#88). BW 2:363 lid 5 eist dat alleen voor een vereniging onder BW 2:360 lid 3; voor de rest is het goed gebruik.

### 4.13 Verwerkersovereenkomst en privacy (eigenaar, 2026-12-15)

Voor de boekhouding is de vereniging verwerkingsverantwoordelijke en Stichting OpenHospi verwerker (AVG art. 4 punt 7 en 8). Voor aanmeldingen, accounts en beveiligingslogs is de stichting zelf verantwoordelijk.

- **De verwerkersovereenkomst** is een eigen tekst met de standaardbepalingen van Besluit (EU) 2021/915 als model (AVG art. 28 lid 6: "geheel of ten dele"). Ongewijzigd overnemen kan niet: bepaling 7.7 onder e vraagt een derdenbeding met elke subverwerker, en Hetzner wijzigt zijn overeenkomst niet per klant. De Nederlandse tekst bindt, de Engelse is ter informatie. Een jurist kijkt de tekst na (#114, #118).
- **Subverwerkers:**

  | Partij | Waarvoor |
  |---|---|
  | Hetzner Online GmbH (Duitsland), met Hetzner Finland Oy | servers, database, sleuteldienst, bestanden en back-ups |
  | Google Workspace | e-mail van OpenCash (#109) |
  | Sentry | foutmeldingen; voor de zekerheid vermeld, want er gaan geen persoonsgegevens van verenigingen heen. AI-functies uit, korte bewaartermijn |

  OpenCash verstuurt zijn e-mail via de SMTP-relay van de Google Workspace van de stichting. De Nonprofits-editie heeft geen EU-dataregio ([Google, dataregio's](https://knowledge.workspace.google.com/admin/compliance/choose-a-geographic-location-for-your-data)); de eigenaar accepteert dat. De doorgifte naar de VS rust op het EU-US Data Privacy Framework, waarvoor Google gecertificeerd is ([Google, kaders voor doorgifte](https://policies.google.com/privacy/frameworks)); naar een land zonder adequaatheidsbesluit gelden standaardbepalingen ([Cloud Data Processing Addendum](https://cloud.google.com/terms/data-processing-addendum), bijlage 3). De verzendlimiet van dit account moet Google nog bevestigen, want zonder betaalde rekening ligt die lager ([Google, SMTP-relay](https://knowledge.workspace.google.com/admin/gmail/advanced/route-outgoing-smtp-relay-messages-through-google)).

  Mollie is zelf verwerkingsverantwoordelijke en Congressus is de verwerker van de vereniging; geen van beide is een subverwerker van OpenCash.
- **Een nieuwe subverwerker** kondigt OpenCash 14 dagen vooraf aan, en de vereniging kan bezwaar maken (AVG art. 28 lid 2). Langer kan niet, want Hetzner geeft OpenCash zelf 14 dagen (verwerkersovereenkomst van Hetzner §6 lid 3).
- **Een datalek** meldt OpenCash binnen 24 uur na de ontdekking aan de vereniging, met een concept voor haar melding bij de AP (AVG art. 33 lid 2). De vereniging meldt zelf, binnen 72 uur (lid 1).
- **Een verzoek van een betrokkene** stuurt OpenCash binnen 5 werkdagen door naar de vereniging (AVG art. 28 lid 3 onder e). De vereniging kan de gegevens van één persoon exporteren.
- **Controle:** elk jaar krijgen alle verenigingen een samenvatting van de beveiliging. Een eigen audit kan op afspraak en op kosten van de vereniging (AVG art. 28 lid 3 onder h).
- **Na het einde** vernietigt OpenCash eerst de sleutel van de vereniging; de back-ups zijn binnen 35 dagen verlopen (4.11).
- **Accepteren** doet een bevoegd bestuurslid (BW 2:45) in de app, met een nieuwe inlog via de eigen route: de uitgever of een passkey. Vragen de statuten om gezamenlijke vertegenwoordiging, dan bevestigt een tweede bestuurslid. OpenCash legt naam, rol, tijdstip, versie en hash van het document vast (AVG art. 28 lid 9). Een nieuwe versie wordt opnieuw in de app geaccepteerd.
- **Geheimhouding:** iedereen in het OpenCash-team tekent een geheimhoudingsverklaring (AVG art. 28 lid 3 onder b).
- **Twee registers van verwerkingen,** als verantwoordelijke en als verwerker (AVG art. 30 lid 1 en 2; #110). De uitzondering van lid 5 geldt niet, want de verwerking is niet incidenteel.
- **De privacyverklaring van OpenCash** (AVG art. 13; #115): de grondslag is de overeenkomst voor accounts en aanmeldingen, en het gerechtvaardigd belang voor beveiligingslogs. De landingspagina heeft geen tracking cookies en geen analytics. Adres, KvK-nummer en contactgegevens van de stichting vult de eigenaar in. Let op: art. 6 lid 1 onder b geldt alleen voor een overeenkomst "waarbij de betrokkene partij is", en bij de aanmelding is de vereniging de partij; dat gaat mee naar de jurist (7).
- **Hulp voor verenigingen:** een model-DPIA (AVG art. 35 lid 7, art. 28 lid 3 onder f), een modelparagraaf voor de eigen privacyverklaring en een model voor het register van art. 30 (#116). Een DPIA is voor een gewone vereniging niet verplicht: ze voldoet aan één criterium van WP248 rev.01, en de richtlijn legt de grens meestal bij twee. Een vereniging met een religieus of politiek doel (AVG art. 9), heel veel leden of minderjarige leden kan er twee halen (lijst van de AP, Stcrt. 2019, 64418).
- Een functionaris gegevensbescherming komt later.

### 4.14 Vorderingen van justitie (eigenaar, 2026-12-15)

- Stichting OpenHospi heeft een vast contactpunt voor vorderingen. Of de termijn van acht uur bij een noodgeval (Verordening (EU) 2023/1543 art. 10 lid 4) voor OpenCash geldt, beoordeelt de jurist; het contactpunt komt er hoe dan ook.
- **Eerst controleren, dan pas voldoen:** de schriftelijke vorm (bij dringende noodzaak mag het mondeling, met de vordering binnen drie dagen op schrift; Sv 126nd lid 3 en 4), de wettelijke grondslag, de machtiging van de rechter-commissaris waar die nodig is (Sv 126nd lid 6, 126ng lid 4), en een smalle omschrijving van de gegevens.
- OpenCash geeft alleen wat het bevel afdwingt, en ontsleutelt alleen op een bevel dat dat afdwingt (Sv 126nh lid 1).
- **De vereniging informeren:**
  - bij een Nederlandse vordering op grond van Sv 126nc tot en met 126ni niet, want daarvoor geldt geheimhouding (Sv 126bb lid 5);
  - bij een Europees verstrekkingsbevel wel, tenzij de autoriteit vraagt het niet te doen (Verordening (EU) 2023/1543 art. 5 lid 7);
  - in elk ander geval vóór de verwerking, tenzij de wet het verbiedt (AVG art. 28 lid 3 onder a).
- Elke vordering komt in een register met een ML-DSA-handtekening dat alleen het bestuur van de stichting kan lezen. Een transparantierapport komt er alleen na juridisch advies.
- Een vordering om te bewaren zet een bewaarbevel op de vereniging (4.11).
- Nog niet ontworpen is langs welke technische weg een bevel tot ontsleutelen wordt uitgevoerd; de sleuteldienst kent alleen de app en break-glass (4.1). Er wordt niets voor gebouwd voordat dat besloten is (#117).

## 5. Integraties

| Koppeling | Doel | Aandachtspunt |
|---|---|---|
| Mollie | Contributie-/ticketbetalingen binnenhalen en boeken via het Mollie-saldo (5.1); per settlement één voorstel, met één klik te bevestigen, volledig automatisch alleen als de vereniging dat aanzet (4.12) | Betalingen die Congressus aanmaakt dragen de webhook-URL van Congressus; OpenCash abonneert zich daarom via Mollie Connect op de next-gen webhooks (`payment.paid`, `refund.*`; `chargeback.*` is bèta) en haalt settlements periodiek op, want daarvoor bestaat geen webhook (Mollie docs `reference/webhooks-new.md`). OAuth (Mollie Connect) per tenant. |
| Congressus | Leden, contributiefacturen en SEPA-incasso | Congressus beheert de machtigingen en maakt het incassobestand; de vereniging uploadt dat zelf bij de bank. OpenCash maakt nooit een incassobestand: het leest de incassobatch en storno's van het bankafschrift en koppelt ze aan de Congressus-facturen. Met een optionele API-sleutel leest OpenCash ook de verkoopfacturen met btw per tarief, de betalingen en de groepen voor de rollen (4.4). Een Congressus-factuur blijft een voorstel tot Congressus een definitieve status documenteert (4.12). `GET /v30/bank` leest OpenCash alleen als hint; OpenCash schrijft niets terug naar Congressus (eigenaar, 2026-12-15). De penningmeester uploadt afschriften in OpenCash; wie ook de facturen in Congressus op betaald wil hebben, uploadt het afschrift daar ook. |
| Bankafschriften | **Eerst handmatige upload** van het exportbestand van elke bank die een rekening voor verenigingen aanbiedt; per bank wordt het formaat in Rust gebouwd: camt.053 voor elke bank, MT940 alleen voor bunq, dat geen camt.053 biedt (eigenaar, 2026-12-15); de app legt per bank uit hoe de export werkt. Alleen rekeningen op naam van de vereniging, geen privérekening van een bestuurslid: de penningmeester verklaart dat de rekening van de vereniging is, de controle bij de aanmelding kijkt mee, en per afschrift controleert OpenCash dat de rekening bij de vereniging hoort. Een afschrift zonder IBAN wordt geweigerd, met uitleg wat de penningmeester moet doen. Een vereniging kan meerdere rekeningen hebben, elk met een eigen afschrift en saldocontrole. Een lezer wordt alleen gebouwd tegen een gepubliceerde formaatbeschrijving, nooit tegen voorbeeldexports; CSV wordt daarom niet gebouwd. In scope: ABN AMRO, ING, Rabobank, de Volksbank (ASN, SNS, RegioBank), Triodos en Qonto met camt.053, en bunq met MT940 (zodra bunq een MT940-beschrijving levert) (eigenaar, 2026-12-14; de formaatbeschrijving levert de eigenaar aan, #48). Een regel wordt per vereniging één keer opgeslagen onder een sleutel: de referentie van de bank waar die er is, anders een afgeleide sleutel uit rekening, datums, bedrag, tegenpartij en omschrijving plus een volgnummer; bericht- en afschrift-id's tellen niet mee, want de Volksbank nummert die per download opnieuw (#21). Alleen de penningmeester van de vereniging importeert. | PSD2-koppeling komt pas later (besluit 2026-12-14), via een partij met vergunning. |
| KvK | Rechtspersoon-check bij aanmelding | Zie 4.3. |

### 5.1 Mollie-betalingen en het Mollie-saldo

Een lid betaalt een ticket of contributie via Mollie, bijvoorbeeld in de webshop of bij een evenement in Congressus. Mollie houdt het geld eerst vast op het Mollie-saldo van de vereniging en maakt het later in één bedrag over naar de bank, na aftrek van de kosten. Hoe vaak, stelt de vereniging zelf in bij Mollie: elke werkdag (elke dag met een Business Account), wekelijks op een vaste dag, maandelijks, op een vaste omzetdag, eventueel pas boven een drempelbedrag, of gepauzeerd; een overboeking in het weekend of op een feestdag schuift naar de volgende werkdag (Mollie API, Balances: `transferFrequency` en `transferThreshold`). Tussen de betaling en de overboeking heeft de vereniging een vordering op Mollie: het geld is van haar, maar nog niet op de bank. Daarvoor is een tussenrekening, geen kruispost en geen bankrekening.

- **Het Mollie-saldo is een eigen rekening onder de vorderingen** (eigenaar, 2026-12-15), op RGS `BVorTusTon` (Tussenrekeningen ontvangsten, 1105900, niveau 4); staat het saldo negatief door terugbetalingen of chargebacks, dan rapporteert OpenCash het op de omslagcode `BSchTusTon` (1228000) onder de schulden. Het is geen liquide middel: BW 2:372 lid 1 noemt alleen "de kasmiddelen, de tegoeden op bank- en girorekeningen, alsmede de wissels en cheques", Mollie is een elektronischgeldinstelling en geen bank, en geld dat zo'n instelling voor betalingen ontvangt is "geen opvorderbare gelden" (Wft art. 3:29c lid 2). Volgens de gebruikersovereenkomst van Mollie heeft de vereniging alleen recht op het nettobedrag na kosten, verrekeningen en eventuele reserves (art. 5.4.1, 5.5, 5.6), en het saldo kan weken blijven staan of negatief worden. Een Mollie Business Account (met eigen IBAN) is wel een betaalrekening en krijgt een bankcode (`BLimBan`). Na elke overboeking staat er alleen nog op wat Mollie nog vasthoudt, en dat is gelijk aan `availableAmount` plus `pendingAmount` van de Balances API, op een eerdere datum volgens het balansrapport (`/v2/balances/{id}/report`). Wijken die twee af, dan toont OpenCash het verschil en waarschuwt bij het afsluiten; afsluiten kan met een reden (4).
- **Bruto boeken.** De opbrengst komt voor het hele bedrag dat het lid betaalt op debiteuren, en op omzet plus te betalen btw volgens de btw-code van de regel (4.8); de kosten van Mollie komen apart op de kosten. Mollie houdt zijn kosten in, maar dat verlaagt de vergoeding niet: de btw gaat over het totale bedrag dat in rekening is gebracht, zonder de btw zelf (Wet OB 1968 art. 8 lid 1 en 2). De uitbetaling van Mollie (een *settlement*) geeft per periode de `revenue` en de `costs`.
- **Afronden en aftrekbare btw.** Mollie geeft de bedragen per settlement-periode met vier decimalen. OpenCash leest ze als exact decimaal, telt per periode en per soort (opbrengst, kosten, btw) op en rondt die som één keer af op centen, de halve cent van nul af; het verschil met het `amount` van de settlement (twee decimalen) komt op de kosten, zodat het Mollie-saldo precies op het overgemaakte bedrag uitkomt. De btw die de vereniging aftrekt, is die van de maandfactuur van Mollie (`invoiceId`, Invoices API), niet de som uit de settlements (Wet OB 1968 art. 15 lid 1 onder a); een verschil boekt OpenCash bij de factuur op de kosten.
- **Eén boeking per gebeurtenis:** de verkoop, de betaling, de kosten en terugbetalingen per settlement, en de overboeking naar de bank. De overboeking verschijnt als regel in "Te verwerken" en OpenCash stelt de boeking op het Mollie-saldo voor aan de hand van de settlement.
- **Eén betaling wordt één keer geboekt.** Een betaling die via Congressus loopt, is zichtbaar in Congressus (`SaleInvoice.payments`) en bij Mollie. OpenCash boekt hem op het betaal-id van Mollie, met een unieke sleutel per vereniging (`.claude/rules/reliability.md`). Of Congressus dat betaal-id meegeeft, staat in geen bron (open vraag 12).

```mermaid
sequenceDiagram
    autonumber
    actor Lid
    participant C as Congressus
    participant M as Mollie
    participant B as Bank
    participant O as OpenCash
    C->>O: Verkoopfactuur ticket € 10,00
    Note over O: Debiteuren 10,00<br/>aan Omzet evenementen 10,00<br/>(zonder btw, bij een belaste verkoop splitst de btw-code)
    Lid->>M: Betaalt € 10,00 met iDEAL
    M->>O: Betaling (webhook, daarna opgehaald bij Mollie)
    Note over O: Mollie-saldo (tussenrekening) 10,00<br/>aan Debiteuren 10,00
    M->>M: Settlement: opbrengst min kosten
    O->>M: Settlements ophalen (periodiek)
    Note over O: Kosten betalingsverkeer 0,29<br/>Te vorderen btw 0,06<br/>aan Mollie-saldo 0,35
    M->>B: Overboeking € 9,65
    B->>O: Bankafschrift, regel in "Te verwerken"
    Note over O: Bank 9,65<br/>aan Mollie-saldo 9,65
    Note over O: Mollie-saldo is weer 0,00<br/>en gelijk aan het saldo bij Mollie
```

Kan de vereniging de btw niet aftrekken, dan gaat de btw op de kosten mee in de kosten (4.7). Een terugbetaling of chargeback keert de verkoop om: debiteuren of omzet en te betalen btw aan Mollie-saldo, met de btw-correctie in het tijdvak van de terugbetaling; de kosten die Mollie daarvoor rekent, boekt OpenCash zoals de andere kosten.

## 6. Besluiten (eigenaar, 2026-12-14)

- **Licentie:** AGPL-3.0-only, copyright OpenHospi. Een OSI-licentie mag verkoop niet verbieden; AGPL dwingt dat elke gehoste of aangepaste versie zijn bron publiceert. Bijdragen via een CLA, zodat dual licensing mogelijk blijft.
- **Inloggen:** eerst het e-mailadres, dan de OIDC-uitgever van de vereniging of een passkey; geen wachtwoorden, geen inlog per e-mail, geen SAML (4.4).
- **Alleen verenigingen:** geen stichtingen, BV's of andere rechtsvormen. De boekhouding van een stichting werkt anders: er zijn geen leden en geen contributie. Doelgroep zijn vooral studie- en studentenverenigingen.
  - Gevolg voor de KvK-check: het gratis endpoint zegt alleen "Rechtspersoon" en kan een vereniging dus niet van een stichting of BV onderscheiden. Tot OpenKvK de rechtsvorm geeft, kijkt alleen de snelle route of de naam een andere rechtsvorm noemt (4.3); verder gaat de aanmelding naar de controle. Dat is in lijn met het eerdere besluit.
  - Een vereniging met beperkte rechtsbevoegdheid ("informele vereniging") hoeft niet ingeschreven te staan bij de KvK. Die mag ook meedoen, zonder KvK-check. Bij de aanmelding is "geen KvK-nummer" een expliciete keuze; een ingevuld KvK-nummer wordt altijd gecontroleerd.
- **Fiscale scope: BTW, VPB en de jaarrekening.** Loonheffingen, kansspelbelasting en ANBI vallen erbuiten: geen salarisadministratie, geen loonaangifte. Studieverenigingen hebben bijna nooit personeel, een loterij is incidenteel en gaat op een gewone grootboekrekening, en een vereniging is vrijwel nooit een ANBI.
  - Betalingen aan personen (vrijwilligersvergoedingen, vacatiegeld en dergelijke) houdt OpenCash bij in een register met waarschuwingen (6.1, eigenaar 2026-12-15).
- **Meertalig: Nederlands en Engels.** Duits staat niet gepland; het komt als een vereniging erom vraagt (eigenaar, 2026-12-15). Elke tekst in de app en op de website loopt via vertalingen; een nieuwe taal is nieuwe vertaalbestanden, geen aanpassing per scherm. Nederlands is de standaard; elke gebruiker kiest zelf een taal. Laravel for Rust 0.3 heeft geen eigen vertaalsysteem (de validatiemeldingen zijn vaste Engelse teksten), dus de opzet is een ontwerpkeuze.
- **Geen verdere juridische controles van bronnen:** RJ 640 wordt niet aangeschaft, en de voorwaarden van de KvK-bron, bedrijfsdata.nl, EUR-Lex en VIES worden niet verder nagelezen (eigenaar, 2026-12-14). De jaarrekening volgt BW Boek 2 en de bronnen van de Belastingdienst.
- **ASVS 5.0:** niveau 2 als basis, niveau 3 voor sleutelbeheer en versleuteling, voor inloggen en sessies, en voor de scheiding tussen verenigingen en de beheerder met een logboek dat niet te vervalsen is. De vastgelegde afwijkingen van niveau 3 (eigenaar, 2026-12-15):
  - **13.3.1** vraagt op niveau 3 een hardwarematige oplossing zoals een HSM. OpenBao is dat niet, hoe het ook ontgrendeld wordt. Onderbouwing: Hetzner biedt geen HSM of KMS aan, en een eigen HSM vraagt colocatie of een tweede aanbieder. Maatregelen: een aparte server en een geoefend draaiboek (4.1); de rest hangt af van hoe OpenBao ontgrendeld wordt (7, vraag 1).
  - **13.3.3** vraagt dat alle cryptografische bewerkingen in een afgeschermde module gebeuren. De app ontsleutelt velden zelf, met sleutels die kort in het geheugen staan. Onderbouwing: elk veld via de sleuteldienst laten lopen maakt elke pagina en elk rapport afhankelijk van veel verzoeken. Maatregelen: een korte bewaartijd in het geheugen, sleutels per vereniging, en een logboek van elk verzoek aan OpenBao met een melding bij afwijkend gebruik. Of rechtstreeks versleutelen met Transit haalbaar is, wordt nagegaan in #96.
  - **6.3.3:** gesynchroniseerde passkeys en leden met één factor (4.4).
- **Bankimport werkt met een lijst "Te verwerken":** een geïmporteerde regel wordt pas geboekt als de penningmeester hem verwerkt. OpenCash stelt per regel een boeking voor (een openstaande factuur, een Congressus-factuur of incassobatch, een Mollie-uitbetaling, of een regel die eerder hetzelfde werd verwerkt), die met één klik wordt bevestigd. Het scherm toont het banksaldo, het saldo in de boekhouding en het verschil met het aantal open regels. Een boekjaar sluit pas als de lijst leeg is; een regel die echt niet te plaatsen is, gaat met een waarschuwing naar de tussenrekening "Nog te verwerken" (RGS `BVorTusTovTvp`, 1106020, Tussenrekening vraagposten; bij een creditsaldo rapporteert OpenCash hem op de omslagcode `BSchTusTovTvp`, 1229020), zodat de balans altijd met het afschrift klopt.
- **E-facturen (UBL / Peppol) inlezen:** na de upload van bonnen (#28).
- **Bank: eerst handmatig.** De app moet eerst zelfstandig werken, met een handmatige upload van bankafschriften. De PSD2-koppeling is voor later.
- **Alleen rapporteren, niet indienen:** OpenCash maakt de overzichten en cijfers voor de BTW- en VPB-aangifte, maar dient niets in bij de Belastingdienst. Er komt dus geen koppeling met Digipoort/SBR.
- **Altijd gratis:** geen abonnementen of betaalde plannen, nooit. OpenCash wordt gefinancierd met donaties. Mollie is er dus alleen voor de betalingen van verenigingen zelf, niet voor onze eigen facturatie.
- **Specificaties zijn het orakel:** alle bronnen (wet- en regelgeving, Belastingdienst/SBR, security/OIDC/PQC, integratie-API's, Laravel for Rust docs) worden gevendord onder `docs/specs/`, gepind in `docs/VERSIONS.md`.
- **Bevindingen bij een bron (eigenaar, 2026-12-15):** OpenCash post voorlopig niets bij een upstream. Elke bevinding wordt uitgewerkt als issue met de labels `upstream-report` en `on-hold`.

### 6.1 Betalingen aan personen (eigenaar, 2026-12-15)

OpenCash maakt geen salarisadministratie en doet geen loonaangifte, maar helpt de vereniging bijhouden wat ze aan personen betaalt, zodat ze ziet wanneer ze een grens nadert.

- **De regels.** Een vrijwilligersvergoeding is geen loon zolang ze binnen de grenzen blijft (Wet LB 1964 art. 2 lid 6 en 7): in 2024 en 2025 € 210 per maand en € 2.100 per jaar, in 2026 € 220 en € 2.200. De bedragen voor 2027 zijn nog niet gepubliceerd en OpenCash raadt ze nooit. De grens geldt per kalenderjaar, nooit per seizoen (Belastingdienst, `sv-vrijwilligersregeling.html`, gevendord). Een bedrag ineens wordt verdeeld over de maanden waarin gewerkt is. Een vergoeding in natura telt voor de factuurwaarde met btw. Een kostenvergoeding alleen telt niet mee, naast een vergoeding wel; een aankoop voor de vereniging telt nooit mee. Boven een grens kan de hele vergoeding loon zijn. De uurnorm uit het Handboek Loonheffingen §18.20 is een richtlijn: in 2026 € 5,75 (onder 21 jaar € 3,40), in 2025 € 5,60 en € 3,30, in 2024 € 5,50 en € 3,25.
- **Wie de regeling mag gebruiken:** een ANBI, een sportorganisatie, of een lichaam dat niet vpb-plichtig of vrijgesteld is (Wet Vpb 1969 art. 6). Trainers bij een sportvereniging zijn vaak werknemer. Vacatiegeld binnen de grenzen is een vrijwilligersvergoeding; daarboven is een bestuurder werknemer als hij onder het gezag van de ALV staat (Uitvoeringsbesluit LB 1965 art. 2c lid 4 onder b houdt hem buiten de toets voor gelijkgestelden).
- **Het register "Betalingen aan personen":** de ontvanger (een koppeling naar het lid of een naam), datum, bedrag in centen, de maanden waarop het slaat, en de soort: vrijwilligersvergoeding, vacatiegeld, in natura, kostenvergoeding, aankoop voor de vereniging, factuur met btw, factuur zonder btw, of loon uit een externe salarisadministratie. Optioneel het aantal uren. Per persoon per jaar een vinkje "21 of ouder" in plaats van een geboortedatum, en nooit een BSN.
- **Wie het register ziet (eigenaar, 2026-12-15):** het bestuur en de kascommissie, niet de commissieleden.
- **Het jaaroverzicht** per persoon per kalenderjaar toont de grenzen van dat jaar met hun bron.
- **Waarschuwingen:** de vereniging mag de regeling dit jaar niet gebruiken; boven de maand- of jaargrens; bij 80% van de jaargrens; een uurtarief boven de norm; de grenzen voor dat jaar zijn onbekend. Boven een grens legt OpenCash uit wat de volgende stappen zijn; het rekent geen loon uit en dient niets in.
- **Uitbetalingen derden (UBD):** een vereniging die inhoudingsplichtig is, moet uitbetalingen aan derden vóór 31 januari opgeven met naam, adres, geboortedatum en bedragen (Uitvoeringsbesluit IB 2001 art. 22a; vrijgesteld zijn vrijwilligers binnen de grenzen en facturen met btw). OpenCash maakt daarvoor alleen een overzicht, met de geboortedatum alleen van die ontvangers. Een vereniging die niet inhoudingsplichtig is, mag geen BSN vastleggen (UAVG art. 46).
- Een bestuursbeurs (WHW art. 7.51) betaalt de onderwijsinstelling aan de student; de vereniging boekt niets.
- OpenCash ondersteunt de regels vanaf belastingjaar 2024. Daarvoor zijn de toestanden van de Wet LB van 2024-01-01, 2024-10-01 en 2025-01-01 nodig; de bronnen staan op #72.

## 7. Open vragen

1. ~~Zero-knowledge?~~ Besloten: optie B. Besloten (2026-12-15): welke velden versleuteld zijn, één server voor OpenBao, geen herstelsleutel per vereniging (4.1), en dat OpenCash bij vertrek of afwijzing niets bewaart (4.3, 4.11). Open:
   - Hoe wordt OpenBao na een herstart ontgrendeld? Met de hand door twee van de drie sleutelhouders: dan ligt de app stil tot zij er zijn. Of automatisch met een sleutel op die server: dan komt OpenBao vanzelf terug, maar wie de server of zijn schijf in handen krijgt, heeft ook de sleutel.
   - Of en wanneer een HSM de sleuteldienst ontgrendelt, en wat dat kost (#96).
   - Hoeveel detail per vereniging het admin-dashboard toont (onderzoek D6), en of we confidential computing later willen (onderzoek D7).
   - De eigenaar heroverweegt vier besluiten van 2026-12-15: break-glass (4.1), het aantal limieten bij de aanmelding (4.3), de hersteloefeningen (4.11) en het register van vorderingen (4.14). Bouw ze niet voordat dat vaststaat.
2. ~~Welke rechtsvormen?~~ Besloten: alleen verenigingen, ook zonder KvK-inschrijving (dan zonder KvK-check).
3. ~~Eigen bankrekening per commissie?~~ Besloten (2026-12-15): ja, een commissie kan een eigen kas of bankrekening hebben. Die rekening is van de vereniging en gekoppeld aan de commissie; de commissie blijft een kostenplaats (4.5).
4. ~~Aangiftes indienen?~~ Besloten: alleen rapporteren, niet indienen.
5. ~~SAML nodig?~~ Besloten: geen SAML. Inloggen via de OIDC-uitgever van de vereniging of een passkey (4.4).
6. ~~Beta-status van Laravel Rust?~~ Besloten: geaccepteerd, zonder extra regels bovenop de gewone omgang met afhankelijkheden.
7. ~~Back-ups en bewaren?~~ Besloten: versleutelde back-ups in twee Hetzner-locaties, Duitsland en Helsinki (Finland). Besloten (2026-12-15): OpenCash volgt een eigen bewaarschema per boekjaar en per document, en verwijdert bij vertrek (4.11). Besloten (2026-12-15): de opzet van de verwerkersovereenkomst, en back-ups die binnen 35 dagen verlopen (4.13).
8. ~~BTW-status bij aanmelding?~~ Besloten: optioneel bij de aanmelding (Ja / Nee / Weet ik niet), later te wijzigen in de instellingen met een ingangsdatum (zie 4.7).
9. ~~Prijsmodel?~~ Besloten: altijd gratis, gefinancierd met donaties via Open Collective. Besloten (2026-12-15): via een fiscal host, want Stichting OpenHospi heeft geen bankrekening en opent er nu geen: er zijn nog geen inkomsten en een rekening kost geld. Open: welke fiscal host. Kandidaat is Open Source Europe (Open Collective Europe ASBL, Brussel), niet de aparte Open Collective Europe Foundation. Die vraagt voor gewone fiscal hosting "no separate legal entity" ([voorwaarden](https://opensourceeurope.org/docs/getting-started/how-to-apply/eligibility/), 2026-11-24), dus ze moet eerst zeggen of ze een project achter Stichting OpenHospi aanneemt.
10. ~~Taal?~~ Besloten: Nederlands is de standaard en elke gebruiker kiest zelf een taal. Besloten (2026-12-15): Duits staat niet gepland; het komt als een vereniging erom vraagt (6).
11. ~~Bankmutaties bij Congressus of bij OpenCash?~~ Besloten (2026-12-15): de penningmeester uploadt het afschrift in OpenCash. OpenCash leest `GET /v30/bank` alleen als hint en schrijft niets terug. Een vereniging die haar facturen in Congressus op betaald wil hebben, uploadt het afschrift daar ook (5; kennisbank 9665410).
12. **Geeft Congressus het betaal-id van Mollie door?** Zonder dat id kan OpenCash een Congressus-betaling en de Mollie-betaling niet zeker aan elkaar koppelen. Na te gaan met een testomgeving van Congressus met Mollie in testmodus; die vragen we aan als de bouw van de Congressus-koppeling begint (eigenaar, 2026-12-15).
13. ~~Aanmelden?~~ Besloten (2026-12-15): naam en e-mail van een afgewezen aanvraag 30 dagen na de definitieve beslissing weg, de beslissing na 12 maanden; de limieten en het controleteam (4.3); de grondslagen in de privacyverklaring (4.13).
14. ~~Inloggen voor leden zonder verenigingsdomein?~~ Besloten (2026-12-15): elke vereniging krijgt een eigen inloglink, en wie bij twee verenigingen hoort, heeft per vereniging een account, met een wissel in de browser (4.4).
15. ~~Tweede factor voor de rollen met de hele boekhouding?~~ Besloten (2026-12-15): een passkey of beveiligingssleutel, geen TOTP; gesynchroniseerde passkeys tellen mee. Leden met één factor kunnen alleen eigen declaraties indienen en lezen en het budgettotaal van hun commissie zien (4.4).
16. ~~Rollen bestuur en commissielid?~~ Besloten (2026-12-15): elk bestuurslid leest alles, het bestuur beslist wie boekt, de voorzitter is een titel zonder extra rechten, commissieleden zien hun eigen budget (4.5).
17. ~~De snelle route met Congressus?~~ Besloten (2026-12-15): de inlog via Congressus bepaalt alleen de volgorde in de wachtrij van de controle en activeert niet (4.3).
18. ~~Post-quantum en inloghandtekeningen?~~ Besloten (2026-12-15): RS256 en ES256 bij het inloggen zijn een uitzondering tot de einddatum van NIST; wat OpenCash ondertekent, gebruikt ML-DSA; HS256 en `none` worden geweigerd (4.2).
19. ~~Een kwijtgeraakt account herstellen?~~ Besloten (2026-12-15): herstelcodes plus een tweede methode; met hulp van één bestuurslid na 24 uur wachttijd die de rest van het bestuur kan stoppen; een herstelcontact buiten het bestuur mag; het OpenCash-team geeft nooit toegang (4.4).
20. ~~Code voor het Mollie-saldo?~~ Besloten (2026-12-15): een tussenrekening onder de vorderingen op `BVorTusTon`, niet de kruisposten onder de liquide middelen (5.1).
21. ~~Vrijwilligersvergoedingen bijhouden?~~ Besloten (2026-12-15): een register van betalingen aan personen met waarschuwingen, als eigen issue (6.1).
22. ~~Automatisch boeken?~~ Besloten (2026-12-15): bankregels en Congressus-facturen zijn voorstellen, een Mollie-settlement is één voorstel met één klik en volledig automatisch alleen als instelling; een automatische boeking legt "OpenCash automatisch", de regel en wie die aanzette vast (4.12).
23. ~~Perioden en budgetten?~~ Besloten (2026-12-15): twee sloten, het btw-tijdvak en het boekjaar, geen maandafsluiting; een budget is netto, heeft versies met de ALV-datum en blokkeert nooit; een commissie is verplicht op resultaatregels, standaard "Algemeen" (4.5, 4.12).
24. ~~Btw-details?~~ Besloten (2026-12-15): elke inkoopregel krijgt een bestemming, pro-rata na #82, het omzetbelastingnummer en btw-id zijn optioneel in de instellingen, en de vpb-vraag staat in de instellingen (4.7).
25. ~~Declaraties en privacy?~~ Besloten (2026-12-15): de kascommissie ziet het IBAN (BW 2:48 lid 2); van een afgewezen declaratie gaan bon en IBAN na 12 maanden weg, de beslissing blijft 7 jaar (4.5).
26. ~~Bankimport: MT940?~~ Besloten (2026-12-15): camt.053 voor elke bank, MT940 alleen voor bunq; de penningmeester verklaart dat de rekening van de vereniging is en OpenCash controleert per afschrift; een gat tussen afschriften is een waarschuwing (5, 4.12). Open: welke bank levert export als ZIP (geen gevendorde beschrijving noemt het)?
27. **Vragen voor de jurist (privacy en strafvordering; #118).** Wie dat is en of het pro bono kan, beslist de eigenaar.
    - Is accepteren in de app geldig, en hoe toont een bestuurslid zijn bevoegdheid aan (BW 2:45; BW 3:15a en 6:227a zijn nog niet gevendord)?
    - Klopt de eigen verwerkersovereenkomst (4.13)?
    - Is OpenCash een aanbieder van een communicatiedienst (Sv 138g), wat vraagt Richtlijn (EU) 2023/1544, en geldt de termijn van acht uur (4.14)?
    - Mag een verwerker weigeren om geboekte administratie eerder te verwijderen (4.11)?
    - Is een verwerker "buiten die instantie" in de zin van AVG art. 9 lid 2 onder d?
    - Wie is verwerkingsverantwoordelijke tussen de ontbinding en het moment dat de bewaarder de export haalt (BW 2:24)?
    - Draagt de overeenkomst met de vereniging de verwerking van de gegevens van de aanvrager (AVG art. 6 lid 1 onder b), of is dat het gerechtvaardigd belang?
    - Geldt het vernietigen van de sleutel als verwijderen van kopieën (AVG art. 28 lid 3 onder g), terwijl bedragen, datums en id's nog hoogstens 35 dagen leesbaar in de back-ups staan (4.11)?
    - Wat mag OpenCash een vereniging vertellen als een bewaarbevel het verwijderen tegenhoudt en geheimhouding geldt (Sv 126bb lid 5)?
