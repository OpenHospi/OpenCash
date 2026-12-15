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

### 4.1 Admin zonder toegang tot boekhoudingen
- Het admin-dashboard is een **aparte app/rol met een eigen DB-gebruiker**. Die gebruiker heeft alleen `SELECT` op metadata-tabellen of views en `INSERT` op de tabellen met beoordelingsbesluiten en het admin-auditlog, geen rechten op boekhoud-, document- of sleuteltabellen. De applicatierol voert een besluit door in de status van de tenant.
- Boekhouddata wordt **per tenant versleuteld (envelope encryption)**. De sleutels staan in een sleutelbeheerder waar de admin-app geen rechten op heeft.
- Supporttoegang alleen via **"break-glass"**: een bestuurslid van de vereniging geeft in de app expliciet en tijdelijk toestemming, en dat wordt gelogd.
- **Besloten (2026-12-14): optie B, geen zero-knowledge.** Per vereniging eigen AES-256-sleutels, ingepakt door een eigen sleuteldienst (OpenBao op aparte Hetzner-servers). De app kan ze gebruiken, admins niet. Break-glass alleen met passkey-toestemming van het bestuur. Onderbouwing: `docs/research/tenant-data-protection.md`.
- Zero-knowledge is overwogen en afgewezen: achtergrondtaken (Mollie-webhooks, de Congressus-sync) moeten data schrijven terwijl niemand is ingelogd.

### 4.2 Post-quantum
- **In transit:** TLS 1.3 met hybride key exchange **X25519MLKEM768** (RFC 10024), via rustls met de aws-lc-rs-provider; Laravel for Rust 0.3 installeert anders ring, dat geen ML-KEM heeft (#18). TLS zelf termineren (rustls/Caddy), niet op een load balancer die geen PQ ondersteunt. Dat moet nog geverifieerd worden voor de Hetzner LB.
- **At rest:** AES-256-GCM. Symmetrische crypto met 256-bit sleutels geldt als PQ-bestendig.
- **Handtekeningen** (audit-log, exports): ML-DSA (FIPS 204), eventueel hybride met ECDSA P-384 (OWASP Post-Quantum Cryptography Cheat Sheet; Ed25519 is daar afgeraden).
- Grootste risico is "harvest now, decrypt later". Daarom heeft PQ-TLS de hoogste prioriteit.

### 4.3 Onboarding en KvK-check
- Nu: `GET https://free.bedrijfsdata.nl/v1.1/kvk?kvk=…`. Die geeft `status`, `found` en een lijst `kvk[]` met `{id, coc, vestiging, name, city, type, active}` (vorm alleen bekend uit gebruik). De check slaagt alleen als `found` waar is en een item met `coc` gelijk aan het opgegeven nummer `type == "Rechtspersoon"` en `active == 1` heeft; elke andere vorm of waarde gaat naar de controle.
- Beperkingen: geen rechtsvorm, geen SBI, geen adres, en geen gedocumenteerde voorwaarden of rate limit. Behandelen als *best effort*, met een fallback naar handmatige review.
- Later: OpenKvK v3: eerst `GET api.overheid.io/v3/openkvk?filters[kvknummer]=…` voor de `slug`, dan `GET /v3/openkvk/{slug}` met `rechtsvormCode`/`rechtsvormOmschrijving`, `sbi` en adres (header `ovio-api-key`). Welke `rechtsvormCode`-waarden een vereniging zijn, staat in geen gevendorde bron en wordt vastgelegd voordat de check erop vertrouwt. Achter één `KvkProvider`-trait, zodat we makkelijk kunnen wisselen.

- **Aanmelden met controle achteraf (eigenaar, 2026-12-14).** Een nieuwe vereniging begint meteen; wat derden bereikt, wacht op een mens van het OpenCash-team. Het grootste risico van een gratis aanmelding is misbruik van uitnodigingsmail (spam of phishing vanaf het OpenCash-domein) en het claimen van het KvK-nummer van een echte vereniging (het handelsregister is openbaar, Handelsregisterwet 2007 art. 21). Inloggen gaat via de OIDC-uitgever van de vereniging of een passkey, zonder wachtwoorden, en er is geen openbare inhoud, dus een volledige wachtkamer is niet nodig (OWASP Business Logic Security Cheat Sheet, "Protect Abuse-friendly Features"; ASVS 5.0 2.4.1).
  - **Statussen:** `pending`, `active`, `rejected`, `suspended`. De server handhaaft ze, nooit alleen de UI (ASVS 5.0 8.3.1).
  - **In afwachting (`pending`)** werkt alles intern: boekjaar, rekeningschema, commissies en budgetten, bankimport, boeken en rapporten, plus één uitnodiging voor een tweede bestuurslid en een klein opslagquotum. Andere uitnodigingen en e-mail, de koppelingen met Mollie en de Congressus-API, en het gewone quotum gaan open na goedkeuring.
  - **Snelle route:** direct `active` als de KvK-check slaagt, de naam geen andere rechtsvorm noemt (Stichting, B.V., N.V., Coöperatie), het nummer nog niet in gebruik is, de daglimiet niet bereikt is, en de aanvrager inlogt via de Congressus-uitgever van de vereniging; later ook als OpenKvK de rechtsvorm vereniging geeft. Geen uitnodigingscodes.
  - **Automatisch afwijzen gebeurt nooit:** een check keurt goed of stuurt naar de controle. Een storing bij de KvK-bron gaat naar de controle, nooit door als geslaagd (AVG art. 22).
  - **Eén administratie per KvK-nummer.** Een tweede aanmelding met hetzelfde nummer gaat als claim naar de controle, met dezelfde neutrale melding als elke controle, zodat niet te zien is wie OpenCash gebruikt (ASVS 5.0 6.3.8).
  - **De controle** ziet alleen metadata (4.1): naam, KvK-uitslag, plaats, inlogtype en uitgever, e-maildomein, bestuursrol, of een tweede bestuurslid bevestigde, en bij een vereniging zonder KvK een korte omschrijving en één openbare link. Doel: binnen 1 werkdag; elke beslissing staat in het auditlog van de admin.
  - **Afwijzen** doet een mens, met een vaste reden en eventueel een toelichting. De administratie wordt alleen-lezen met 30 dagen voor export en bezwaar; een tweede admin beslist over het bezwaar (ASVS 5.0 2.3.5). Daarna worden de administratie, de sleutel en de documenten verwijderd; hoe dat zich verhoudt tot de bewaarplicht (BW 2:10, AWR art. 52) staat open (7).
  - **Gegevens (AVG art. 5 lid 1 onder c):** geen geboortedatum, kopie identiteitsbewijs of uittreksel. Rate limits per IP, per account en een daglimiet op nieuwe administraties (ASVS 5.0 2.1.3); geen captcha bij de start.

### 4.4 Inloggen: e-mail eerst, dan de uitgever of een passkey
- Laravel Rust heeft Google, GitHub en Microsoft (Entra, `MICROSOFT_TENANT`) ingebouwd. Custom OIDC kan via de `social::Driver`-trait.
- De docs configureren providers via env (globaal) en registreren ze bij het opstarten; ze noemen geen `nonce` en geen handtekeningcontrole van het ID-token (`social-login.md`). Wij hebben **per-tenant config** in de DB nodig (eigen Entra-tenant of eigen OIDC-issuer). Of die op `social::Driver` past of een eigen OIDC-client wordt, beslissen we voor de bouw (#45); `nonce`, JWKS en `iss` controleren we hoe dan ook zelf.
- **Besluit: eerst het e-mailadres, dan de uitgever of een passkey (eigenaar, 2026-12-14).** Het inlogscherm vraagt alleen het e-mailadres, zoals claude.ai, zonder rij knoppen. Is voor het domein van het adres een uitgever van de vereniging ingesteld (Congressus, Entra, Google Workspace of een eigen IdP zoals Okta, Keycloak of Authentik via de generieke OIDC-driver: issuer-URL + discovery, client-id/secret per tenant), dan gaat de gebruiker daarheen. Zonder uitgever logt de gebruiker in met een **passkey** (WebAuthn met gebruikersverificatie; ASVS 5.0 V6.3 noemt "device-bound passkeys" als hardwarematige factor voor niveau 3, 6.3.3). Zo meldt de eerste penningmeester zich aan voordat er een uitgever is: e-mailadres bevestigen via een link, passkey aanmaken, herstelcodes bewaren.
  - Geen wachtwoorden en geen SAML. Inloggen met een link of code per e-mail kan niet: ASVS 5.0 6.3.6 (niveau 3) verbiedt e-mail als inlogfactor, want wie de mailbox overneemt, heeft dan de boekhouding. Een e-mail bevestigt alleen een adres of brengt een uitnodiging. TOTP is nooit de enige inlog en nooit de tweede factor voor een rol met de hele boekhouding.
  - OpenCash registreert zelf geen Google- of Microsoft-app voor iedereen (eigenaar, 2026-12-14); Google en Entra zijn alleen de eigen uitgever van een vereniging, die de vereniging zelf registreert. Ondersteunt een computer geen passkey, dan is de telefoon de sleutel (een QR-code scannen, WebAuthn over meerdere apparaten) of een fysieke beveiligingssleutel. Een kwijt apparaat: herstelcodes of een reset door een ander bestuurslid.
  - Het antwoord op een e-mailadres verraadt niet of er een account bestaat (ASVS 5.0 6.3.8).
  - **Eigen inloglink per vereniging (eigenaar, 2026-12-15).** De meeste studenten hebben een gmail- of universiteitsadres, dat niet naar een uitgever routeert. Daarom krijgt elke vereniging een eigen inlogadres (zoals `opencash.nl/v/<naam>`) dat direct naar haar uitgever gaat, of naar de passkey als ze er geen heeft; de uitnodigingsmail gebruikt die link. De link verraadt alleen dat die vereniging OpenCash gebruikt, wat de vereniging zelf deelt.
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
- Een commissie heeft geen eigen bankrekening; alle rekeningen zijn van de vereniging (eigenaar, 2026-12-14).
- Per commissie: een budget per boekjaar en de stand ten opzichte van het budget.
- **Rollen (eigenaar, 2026-12-14).** De **penningmeester** is de penningmeester van de vereniging en eindverantwoordelijk voor alles financieel en importeert bankafschriften, boekt, betaalt en keurt declaraties goed. Elk ander gebruik heet naar zijn rol:
  - **Commissie-penningmeester:** per commissie aan te zetten door de vereniging, standaard uit. Ziet het eigen budget, de eigen boekingsregels en wat er over is, nooit de bank, saldi of andere commissies. Dient declaraties in. Boekt niet.
  - **Indieners van declaraties:** wie geld voorschiet, kan een declaratie met bon indienen. De vereniging kiest wie dat mag: commissie-penningmeesters, commissieleden, of alle leden. Een indiener ziet alleen de eigen declaraties en hun status.
  - **Kascommissie:** leest de hele administratie van één boekjaar voor de controle (BW 2:48 lid 2), wijzigt niets, en verliest de toegang na de controle. Het bestuur nodigt de leden uit.
- **Declaraties:** de penningmeester keurt goed, betaalt en boekt; de commissie-penningmeester keurt niet goed. Een bon wordt bewaard zolang de bewaarplicht geldt (BW 2:10 lid 3).
- Elke gebruiker logt in via de OIDC-uitgever van de vereniging (bijvoorbeeld Congressus) of met een passkey (4.4); toegang via een link zonder account is er niet.
- **Declaraties naast Congressus (eigenaar, 2026-12-14).** Congressus heeft geen declaratiemodule: het regelt alleen wat de vereniging ontvangt (facturen, incasso, betalingen), en de API heeft geen endpoints voor declaraties, crediteuren, grootboekrekeningen of kostenplaatsen. OpenCash vult dat aan. Wie met Congressus inlogt, krijgt naam en e-mail vooraf ingevuld, en de commissie als het lid in een gekoppelde groep zit. Het IBAN en de BIC komen uit Congressus als de vereniging dat aanzet (een instelling, standaard aan); het lid bevestigt ze. Congressus geeft geen tenaamstelling, dus het lid vult die zelf in of bevestigt de voorgestelde naam, en een IBAN uit Congressus kan verouderd zijn (kennisbank 4449174).
- **Declaratieportaal (eigenaar, 2026-12-14).** Een indiener vult in: de bon of factuur (foto of PDF, verplicht), datum van de uitgave, bedrag, eventueel het btw-bedrag van de bon, de reden of het doel, de commissie, en het IBAN met de tenaamstelling voor de terugbetaling, plus een verklaring dat de kosten voor de vereniging zijn gemaakt. De bon is het bewijsstuk dat de vereniging bewaart zolang de bewaarplicht loopt (open vraag 7). Wil de vereniging btw aftrekken, dan moet de bon een factuur zijn: tot en met € 100 volstaat een vereenvoudigde factuur met datum, leverancier, omschrijving en btw-bedrag (Wet OB 1968 art. 34d lid 1 onder a, art. 35a lid 2); daarboven moet de factuur op naam en adres van de vereniging staan (art. 35a lid 1). OpenCash waarschuwt als iets daarvan ontbreekt, en boekt de btw dan als kosten. Het IBAN is een persoonsgegeven: alleen de penningmeester ziet het, het staat versleuteld, en het wordt opnieuw gebruikt alleen als de indiener dat kiest. De penningmeester keurt goed of af, met een reden.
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

### 4.8 Rekeningschema op RGS (eigenaar, 2026-12-14)

- Elke grootboekrekening van een vereniging draagt een code uit het Referentie Grootboekschema (RGS). De rapporten voor de jaarrekening en de VPB draaien op die code (en de bovenliggende codes), nooit op het nummer of de naam. De vereniging kiest zelf nummer, naam en vertaling. RGS staat eigen nummering en omschrijvingen toe, zolang de referentiecode zelf niet verandert (referentiegrootboekschema.nl, "Opbouw RGS").
- **Rekeningnummers (eigenaar, 2026-12-14).** Naast de RGS-code heeft elke rekening een verplicht nummer in het decimale rekeningstelsel (het "stelsel Bakker": het eerste cijfer is de rubriek). Dat nummer ziet en typt de penningmeester; de RGS-code stuurt de rapporten. Geen wet of norm schrijft nummers voor (BW 2:10 lid 1, AWR art. 52), en RGS zegt: "ondernemers mogen ook een eigen nummering aanhouden" (referentiegrootboekschema.nl, "Opbouw RGS"). Alle gangbare pakketten werken zo.
  - Alleen cijfers, opgeslagen als tekst zodat de voorloopnul van rubriek 0 blijft. Elke vereniging kiest één lengte, 4, 5 of 6 cijfers (standaard 4, zoals in vrijwel elk schema voor verenigingen), en elk nummer in die administratie heeft die lengte, zodat rubriek en volgorde kloppen. Een andere lengte kiezen nummert alles om door rechts nullen toe te voegen (4210 wordt 421000). Geen punten (8000.10); een verdere splitsing krijgt een nummer in de ruimte ertussen.
  - Uniek per vereniging, ook voor uitgezette rekeningen. Boekingen verwijzen naar de rekening zelf, nooit naar het nummer, dus een nummer wijzigen mag, ook na een afgesloten boekjaar, en komt in het auditlog.
  - Het RGS-referentienummer (zoals 1003000) is nooit het rekeningnummer: RGS nummert dat om bij een nieuwe versie.
  - Past het eerste cijfer niet bij de RGS-code (een balanscode met een nummer in 4 tot 9, of andersom), dan waarschuwt OpenCash; het weigert niet, want de rubrieken zijn een gewoonte zonder norm.
  - De standaardlijst volgt de rubrieken: 0 vaste activa en eigen vermogen, 1 kas, bank, vorderingen en schulden, 2 tussenrekeningen (het Mollie-saldo, kruisposten, vraagposten), 3 voorraad, 4 alle kosten, 7 alleen inkoopwaarde van wat de vereniging verkoopt (bar, merchandise, boeken), 8 opbrengsten (contributie, subsidies, sponsoring, deelnemersbijdragen, bar), 9 financiële posten en vpb. Groepen per honderd, rekeningen per tien. Activiteitskosten staan in 4 naar hun aard, met de commissie als dimensie (pakketten voor verenigingen en RGS MKB gebruiken 7 voor inkoopwaarde; GBNED, "Voorstel Boekingsdimensies in RGS MKB").
  - **Een bestaand schema importeren:** de nummers van de vereniging blijven, OpenCash stelt per rekening een RGS-code voor en de penningmeester bevestigt; op een rekening zonder RGS-code kan niet geboekt worden. Een rekening per commissie (zoals 4210 Kosten Acie) koppelt OpenCash aan een rekening naar aard plus de commissie als dimensie; de penningmeester bevestigt elke koppeling. Bij een overstap aan het begin van een boekjaar gaan alleen de beginbalansen mee. Bij een overstap midden in het jaar krijgen de ingelezen regels de commissie en de RGS-code van de koppeling, en blijft de oude rekening alleen bestaan voor die historie, uitgezet voor nieuwe boekingen. De koppeltabel blijft bewaard voor vergelijkingen met vorige jaren.
- Een nieuwe vereniging start met een standaardlijst van 76 rekeningen voor studie- en studentenverenigingen (eigenaar, 2026-12-15): `docs/research/default-chart-of-accounts.md`, met de rijen als data in `default-chart-of-accounts.csv`. Elke rij is gecontroleerd tegen het RGS 3.9-werkboek met `scripts/rgs/check-default-chart.py`. RGS 3.9 heeft geen selectie voor verenigingen; de lijst is ons eigen ontwerp. Bijzondere baten en lasten krijgen geen rekening, omdat RGS er geen code voor heeft.
- De penningmeester past het schema aan: elke andere RGS-rekening aanzetten uit de volledige lijst, eigen rekeningen toevoegen onder een RGS-code, hernoemen, vertalen en uitzetten. Rekeningen voor btw, voorraad en vpb verschijnen alleen als de status van de vereniging erom vraagt.
- Wat niet mag: een rekening verwijderen waarop ooit geboekt is (wel uitzetten bij saldo nul), de RGS-code van een afgesloten boekjaar wijzigen, en samenvoegen anders dan met een overboeking. De RGS-code hoort bij de rekening per boekjaar: een nieuwe code (door een eigen keuze of een nieuwe RGS-versie, zie hieronder) geldt alleen voor open boekjaren, en de rapporten van een afgesloten boekjaar blijven op de code van dat jaar. Geboekte posten veranderen nooit.
- Commissies blijven een dimensie op de boekingsregel, geen eigen rekeningen.
- De btw-rubriek komt van een btw-code per boekingsregel, niet van de rekening: één rekening (zoals contributie) kan belaste en vrijgestelde omzet dragen.
- Voor de vpb is een vereniging alleen belastingplichtig voor zover zij een onderneming drijft (Wet Vpb 1969 art. 2 lid 8). Of een post bij de onderneming hoort, is een standaard per rekening die per boekingsregel aan te passen is.
- Elk boekjaar legt vast welke RGS-versie geldt. Bij een nieuwe versie stelt OpenCash de overstap voor het volgende boekjaar voor en bevestigt de penningmeester die.
- De baten en lasten volgen de categoriale indeling: de `W`-codes van RGS naar hun aard (zoals `WOmz`, `WOvb`, `WKpr`, `WPer`, `WAfs`, `WBed`, `WFbe`); RJ 640 wordt niet aangeschaft.
- RGS 3.9 heeft geen selectie voor verenigingen, en codes als contributie, donaties, sponsoring, subsidies en bestemmingsreserves staan niet in de MKB-selectie. OpenCash laadt daarom het volledige RGS-schema.

### 4.9 Boekjaar en bestuursperiodes (eigenaar, 2026-12-14)

- Het boekjaar is het kalenderjaar, tenzij de statuten een ander boekjaar aanwijzen (BW 2:10a). Veel verenigingen lopen van september tot augustus; elke vereniging stelt de begindatum in.
- Een boekjaar duurt twaalf maanden. Een korter of langer boekjaar is er alleen als eerste boekjaar van een nieuwe vereniging (vanaf de oprichtingsdatum) of als overgangsjaar bij een wijziging van de statuten; OpenCash legt de oprichtings- of statutendatum vast. Het bestuur maakt binnen zes maanden na afloop van het boekjaar de balans en de staat van baten en lasten (BW 2:10 lid 2). Voor de vpb geldt het boekjaar als jaar (Wet Vpb 1969 art. 7 lid 4).
- Een halfjaarlijks bestuur verandert het boekjaar niet. Een **bestuursperiode** is een periode binnen het boekjaar met een eigen overzicht en een overdrachtsrapport (stand van de rekeningen, open declaraties, open posten, budgetten per commissie) bij de wissel van bestuur.
- De btw-tijdvakken volgen het kalenderjaar; bij een boekjaar van twaalf maanden dat niet met het kalenderjaar samenvalt, gelden boekjaarkwartalen en -maanden (Uitvoeringsregeling AWR 1994 art. 25 lid 2). OpenCash toont de cijfers per tijdvak dat voor de vereniging geldt.

### 4.10 Bijlagen en documentarchief (eigenaar, 2026-12-14)

- Elke bon, factuur, declaratie en elk bankafschrift komt in één archief per vereniging, te doorzoeken en te filteren op datum, bedrag, tegenpartij, commissie, boekjaar en status (gekoppeld aan een boeking of nog niet).
- PDF's en foto's zijn in de browser te bekijken naast de boeking, zonder te downloaden.
- Een postvak "Nog te koppelen" toont documenten zonder boeking; OpenCash stelt een koppeling voor met een bankregel op bedrag en datum.
- Een document dat bij een geboekte post hoort, is niet te verwijderen zolang de bewaarplicht loopt (BW 2:10 lid 3). Documenten staan versleuteld onder de sleutel van de vereniging.
- Tekstherkenning (bedrag, datum en leverancier van een bon aflezen) draait alleen op onze eigen servers; een document gaat nooit naar een externe dienst.

## 5. Integraties

| Koppeling | Doel | Aandachtspunt |
|---|---|---|
| Mollie | Contributie-/ticketbetalingen binnenhalen en boeken via het Mollie-saldo (5.1) | Betalingen die Congressus aanmaakt dragen de webhook-URL van Congressus; OpenCash abonneert zich daarom via Mollie Connect op de next-gen webhooks (`payment.paid`, `refund.*`; `chargeback.*` is bèta) en haalt settlements periodiek op, want daarvoor bestaat geen webhook (Mollie docs `reference/webhooks-new.md`). OAuth (Mollie Connect) per tenant. |
| Congressus | Leden, contributiefacturen en SEPA-incasso | Congressus beheert de machtigingen en maakt het incassobestand; de vereniging uploadt dat zelf bij de bank. OpenCash maakt nooit een incassobestand: het leest de incassobatch en storno's van het bankafschrift en koppelt ze aan de Congressus-facturen. Met een optionele API-sleutel leest OpenCash ook de verkoopfacturen met btw per tarief, de betalingen en de groepen voor de rollen (4.4). |
| Bankafschriften | **Eerst handmatige upload** van het exportbestand van elke bank die een rekening voor verenigingen aanbiedt; per bank wordt het formaat in Rust gebouwd: camt.053 waar de bank het biedt, MT940 waar niet (bunq heeft geen camt.053; de Volksbank biedt geen MT940 meer). Alleen rekeningen op naam van de vereniging, geen privérekening van een bestuurslid. Een lezer wordt alleen gebouwd tegen een gepubliceerde formaatbeschrijving, nooit tegen voorbeeldexports; CSV wordt daarom niet gebouwd. In scope: ABN AMRO, ING, Rabobank, de Volksbank (ASN, SNS, RegioBank), Triodos, bunq (zodra bunq een MT940-beschrijving levert) en Qonto (eigenaar, 2026-12-14; de formaatbeschrijving levert de eigenaar aan, #48). Een regel wordt per vereniging één keer opgeslagen onder een sleutel: de referentie van de bank waar die er is, anders een afgeleide sleutel uit rekening, datums, bedrag, tegenpartij en omschrijving plus een volgnummer; bericht- en afschrift-id's tellen niet mee, want de Volksbank nummert die per download opnieuw (#21). Alleen de penningmeester van de vereniging importeert. | PSD2-koppeling komt pas later (besluit 2026-12-14), via een partij met vergunning. |
| KvK | Rechtspersoon-check bij aanmelding | Zie 4.3. |

### 5.1 Mollie-betalingen en het Mollie-saldo

Een lid betaalt een ticket of contributie via Mollie, bijvoorbeeld in de webshop of bij een evenement in Congressus. Mollie houdt het geld eerst vast op het Mollie-saldo van de vereniging en maakt het later in één bedrag over naar de bank, na aftrek van de kosten. Hoe vaak, stelt de vereniging zelf in bij Mollie: elke werkdag (elke dag met een Business Account), wekelijks op een vaste dag, maandelijks, op een vaste omzetdag, eventueel pas boven een drempelbedrag, of gepauzeerd; een overboeking in het weekend of op een feestdag schuift naar de volgende werkdag (Mollie API, Balances: `transferFrequency` en `transferThreshold`). Tussen de betaling en de overboeking heeft de vereniging een vordering op Mollie: het geld is van haar, maar nog niet op de bank. Daarvoor is een tussenrekening, geen kruispost en geen bankrekening.

- **Het Mollie-saldo is een eigen rekening onder de vorderingen** (eigenaar, 2026-12-15), op RGS `BVorTusTon` (Tussenrekeningen ontvangsten, 1105900, niveau 4); staat het saldo negatief door terugbetalingen of chargebacks, dan rapporteert OpenCash het op de omslagcode `BSchTusTon` (1228000) onder de schulden. Het is geen liquide middel: BW 2:372 lid 1 noemt alleen "de kasmiddelen, de tegoeden op bank- en girorekeningen, alsmede de wissels en cheques", Mollie is een elektronischgeldinstelling en geen bank, en geld dat zo'n instelling voor betalingen ontvangt is "geen opvorderbare gelden" (Wft art. 3:29c lid 2). Volgens de gebruikersovereenkomst van Mollie heeft de vereniging alleen recht op het nettobedrag na kosten, verrekeningen en eventuele reserves (art. 5.4.1, 5.5, 5.6), en het saldo kan weken blijven staan of negatief worden. Een Mollie Business Account (met eigen IBAN) is wel een betaalrekening en krijgt een bankcode (`BLimBan`). Na elke overboeking staat er alleen nog op wat Mollie nog vasthoudt, en dat is gelijk aan `availableAmount` plus `pendingAmount` van de Balances API, op een eerdere datum volgens het balansrapport (`/v2/balances/{id}/report`). Een periode sluit pas als die twee gelijk zijn.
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
- **Fiscale scope: BTW, VPB en de jaarrekening.** Loonheffingen, kansspelbelasting en ANBI vallen erbuiten. Studieverenigingen hebben bijna nooit personeel, een loterij is incidenteel en gaat op een gewone grootboekrekening, en een vereniging is vrijwel nooit een ANBI.
  - Vrijwilligersvergoedingen per persoon per jaar bijhouden, met een waarschuwing bij het wettelijke maximum, is een wens zonder issue (open vraag 21).
- **Meertalig: Nederlands en Engels, later mogelijk Duits.** Elke tekst in de app en op de website loopt via vertalingen; een nieuwe taal is nieuwe vertaalbestanden, geen aanpassing per scherm. Nederlands is de standaard; elke gebruiker kiest zelf een taal. Laravel for Rust 0.3 heeft geen eigen vertaalsysteem (de validatiemeldingen zijn vaste Engelse teksten), dus de opzet is een ontwerpkeuze.
- **Geen verdere juridische controles van bronnen:** RJ 640 wordt niet aangeschaft, en de voorwaarden van de KvK-bron, bedrijfsdata.nl, EUR-Lex en VIES worden niet verder nagelezen (eigenaar, 2026-12-14). De jaarrekening volgt BW Boek 2 en de bronnen van de Belastingdienst.
- **ASVS 5.0:** niveau 2 als basis, niveau 3 voor sleutelbeheer en versleuteling, voor inloggen en sessies, en voor de scheiding tussen verenigingen en de beheerder met een logboek dat niet te vervalsen is.
- **Bankimport werkt met een lijst "Te verwerken":** een geïmporteerde regel wordt pas geboekt als de penningmeester hem verwerkt. OpenCash stelt per regel een boeking voor (een openstaande factuur, een Congressus-factuur of incassobatch, een Mollie-uitbetaling, of een regel die eerder hetzelfde werd verwerkt), die met één klik wordt bevestigd. Het scherm toont het banksaldo, het saldo in de boekhouding en het verschil met het aantal open regels. Een periode of boekjaar sluit pas als de lijst leeg is; een regel die echt niet te plaatsen is, gaat met een waarschuwing naar de tussenrekening "Nog te verwerken" (RGS `BVorTusTovTvp`, 1106020, Tussenrekening vraagposten; bij een creditsaldo rapporteert OpenCash hem op de omslagcode `BSchTusTovTvp`, 1229020), zodat de balans altijd met het afschrift klopt.
- **E-facturen (UBL / Peppol) inlezen:** na de upload van bonnen (#28).
- **Bank: eerst handmatig.** De app moet eerst zelfstandig werken, met een handmatige upload van bankafschriften. De PSD2-koppeling is voor later.
- **Alleen rapporteren, niet indienen:** OpenCash maakt de overzichten en cijfers voor de BTW- en VPB-aangifte, maar dient niets in bij de Belastingdienst. Er komt dus geen koppeling met Digipoort/SBR.
- **Altijd gratis:** geen abonnementen of betaalde plannen, nooit. OpenCash wordt gefinancierd met donaties. Mollie is er dus alleen voor de betalingen van verenigingen zelf, niet voor onze eigen facturatie.
- **Specificaties zijn het orakel:** alle bronnen (wet- en regelgeving, Belastingdienst/SBR, security/OIDC/PQC, integratie-API's, Laravel for Rust docs) worden gevendord onder `docs/specs/`, gepind in `docs/VERSIONS.md`.

## 7. Open vragen

1. ~~Zero-knowledge?~~ Besloten: optie B. Nog open (onderzoek D2 tot D10): wie de sleutelhouders zijn en de scheiding van taken, Shamir of HSM, welke velden versleuteld worden, de regels voor break-glass (één of twee bestuursleden, met welke factor), het detail van het admin-dashboard, een herstelsleutel per vereniging, het beleid bij een vordering van justitie, en wat er met de data gebeurt als een vereniging vertrekt of wordt afgewezen (bewaarplicht).
2. ~~Welke rechtsvormen?~~ Besloten: alleen verenigingen, ook zonder KvK-inschrijving (dan zonder KvK-check).
3. ~~Eigen bankrekening per commissie?~~ Besloten: nee. Een commissie is een kostenplaats; alle rekeningen zijn van de vereniging.
4. ~~Aangiftes indienen?~~ Besloten: alleen rapporteren, niet indienen.
5. ~~SAML nodig?~~ Besloten: geen SAML. Inloggen via de OIDC-uitgever van de vereniging of een passkey (4.4).
6. ~~Beta-status van Laravel Rust?~~ Besloten: geaccepteerd, zonder extra regels bovenop de gewone omgang met afhankelijkheden.
7. ~~Back-ups?~~ Besloten: versleutelde back-ups in twee Hetzner-locaties, Duitsland en Helsinki (Finland). Bewaarplicht: zeven jaar (BW 2:10 lid 3, AWR art. 52 lid 4), voor gegevens over onroerende zaken negen jaar na het jaar van ingebruikname (Wet OB 1968 art. 34a). De termijn begint pas als een stuk niet meer actueel is (Belastingdienst, "Hoelang moet u gegevens bewaren?"). Open: de tekst van de verwerkersovereenkomst met de verenigingen.
8. ~~BTW-status bij aanmelding?~~ Besloten: optioneel bij de aanmelding (Ja / Nee / Weet ik niet), later te wijzigen in de instellingen met een ingangsdatum (zie 4.7).
9. ~~Prijsmodel?~~ Besloten: altijd gratis, gefinancierd met donaties via Open Collective, beheerd door Stichting OpenHospi zelf. Open: een independent collective vraagt een eigen bankrekening van de stichting; zonder die rekening kan alleen een fiscal host het geld beheren.
10. ~~Taal?~~ Besloten: Nederlands is de standaard en elke gebruiker kiest zelf een taal. Open: wanneer komt Duits?
11. **Bankmutaties bij Congressus of bij OpenCash?** Congressus leest zelf CAMT.053 in en koppelt bankregels aan zijn facturen, ook Mollie-uitbetalingen (kennisbank 9665410; pakket Pro of Enterprise). OpenCash doet hetzelfde voor de boekhouding. Open: uploadt de penningmeester het afschrift in beide, of leest OpenCash de koppelstatus uit Congressus (`GET /v30/bank`, `SaleInvoice.payments`)?
12. **Geeft Congressus het betaal-id van Mollie door?** Zonder dat id kan OpenCash een Congressus-betaling en de Mollie-betaling niet zeker aan elkaar koppelen. Na te gaan met een testomgeving van Congressus met Mollie in testmodus.
13. **Aanmelden:** hoe lang bewaren we een afgewezen aanvraag (voorstel: de beslissing 12 maanden, naam en e-mail na 30 dagen weg), welke daglimiet op nieuwe administraties, wie zit in het controleteam, en de privacytekst bij de aanmelding (AVG art. 13).
14. ~~Inloggen voor leden zonder verenigingsdomein?~~ Besloten (2026-12-15): elke vereniging krijgt een eigen inloglink (4.4). Open: krijgt iemand in twee verenigingen één account met een wissel, of een account per vereniging?
15. ~~Tweede factor voor de rollen met de hele boekhouding?~~ Besloten (2026-12-15): een passkey of beveiligingssleutel, geen TOTP; gesynchroniseerde passkeys tellen mee, met de onderbouwing en maatregelen in 4.4. Open: wat geldt voor gewone leden die alleen met een Congressus-wachtwoord inloggen (ASVS 5.0 6.3.3 vraagt op niveau 2 MFA voor iedereen)?
16. **Rollen bestuur en commissielid.** Wat mag een bestuurslid dat geen penningmeester is, en een commissielid, zien en doen; is er een rol voorzitter?
17. **De snelle route met Congressus.** Inloggen via een Congressus-site bewijst niet dat die site bij het gecontroleerde KvK-nummer hoort. Welk bewijs telt, en wanneer in de aanmelding gebeurt die inlog?
18. **Post-quantum en inloghandtekeningen.** ID-tokens van Congressus zijn RS256 en passkeys meestal ES256, beide klassiek. Vallen die buiten de harde PQ-eis (4.2)?
19. **Een kwijtgeraakt account herstellen.** Is één ander bestuurslid genoeg of zijn het er twee, en hoe herstelt een vereniging met maar één bestuurslid (ASVS 5.0 6.4.4)?
20. ~~Code voor het Mollie-saldo?~~ Besloten (2026-12-15): een tussenrekening onder de vorderingen op `BVorTusTon`, niet de kruisposten onder de liquide middelen (5.1).
21. **Vrijwilligersvergoedingen bijhouden:** wanneer, en als eigen issue?
22. **Automatisch boeken.** Welke gebeurtenissen boekt OpenCash zonder bevestiging (Mollie-betalingen en -settlements, Congressus-verkoopfacturen), en welke zijn alleen een voorstel? Wie staat dan als boeker?
23. **Perioden en budgetten.** Wat is een periode die sluit (maand, btw-tijdvak of bestuursperiode) en wat weigert die? Gaat een commissiebudget over kosten alleen of over kosten min opbrengsten, en mag het midden in het jaar wijzigen? Op welke rekeningen is een commissie verplicht?
24. **Btw-details.** Ondersteunt OpenCash een pro-rata-aftrek voor een vereniging met vrijgestelde en belaste activiteiten? Vraagt OpenCash het omzetbelastingnummer? Hoe vertalen de antwoorden Ja / Nee / Weet ik niet zich naar de btw- en vpb-status?
25. **Declaraties en privacy.** Mag de kascommissie het IBAN van een declaratie zien (4.5 zegt alleen de penningmeester)? Hoe lang blijft de bon van een afgewezen declaratie bewaard?
26. **Bankimport: MT940 en ZIP.** Komt MT940 alleen voor een bank zonder camt.053 (nu alleen bunq), of ook voor ABN AMRO, Triodos en ING naast hun camt.053? Welke bank levert export als ZIP (geen gevendorde beschrijving noemt het)? Hoe controleert OpenCash dat een rekening op naam van de vereniging staat (`Acct/Ownr` is optioneel)? En een gat tussen twee afschriften: waarschuwen of weigeren?
