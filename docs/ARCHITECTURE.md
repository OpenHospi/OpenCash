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
| Queue | `database` om te starten, `redis` later | Voor bank-sync, Mollie-webhooks en KvK-checks. |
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
    AUTH[Auth + SSO per tenant\nGoogle / Microsoft / OIDC]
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
    ADM[Alleen metadata:\nabonnement, gebruik, status]
  end
  subgraph Extern
    KVK[KvK: free.bedrijfsdata.nl\nlater OpenKvK]
    MOL[Mollie]
    CON[Congressus\nledenadministratie]
    PSD2[Bank via PSD2-aggregator]
  end
  UI --> AUTH --> LEDGER
  LEDGER --> RULES
  LEDGER --> COMM
  INT --> Q --> LEDGER
  INT --- KVK & MOL & CON & PSD2
  LEDGER --> DB
  DB -. sleutels .- KMS
  ADM -->|geen toegang tot boekhouding| DB
```

## 4. Kernbeslissingen

### 4.1 Admin zonder toegang tot boekhoudingen
- Het admin-dashboard is een **aparte app/rol met een eigen DB-gebruiker**. Die gebruiker heeft alleen `SELECT` op metadata-tabellen of views, niet op de boekhoudtabellen.
- Boekhouddata wordt **per tenant versleuteld (envelope encryption)**. De sleutels staan in een sleutelbeheerder waar de admin-app geen rechten op heeft.
- Supporttoegang alleen via **"break-glass"**: de klant geeft expliciet en tijdelijk toestemming, en dat wordt gelogd.
- **Besloten (2026-12-14): optie B, geen zero-knowledge.** Per vereniging eigen AES-256-sleutels, ingepakt door een eigen sleuteldienst (OpenBao op aparte Hetzner-servers). De app kan ze gebruiken, admins niet. Break-glass alleen met passkey-toestemming van het bestuur. Onderbouwing: `docs/research/tenant-data-protection.md`.
- ~~Open keuze:~~ wil je *zero-knowledge*, waarbij zelfs de server de data niet zonder de gebruiker kan ontsleutelen? Dat is veel strenger, maar het botst met achtergrondtaken (bank-sync, Mollie-webhooks) die de data moeten kunnen schrijven terwijl niemand is ingelogd.

### 4.2 Post-quantum
- **In transit:** TLS 1.3 met hybride key exchange **X25519MLKEM768** (rustls ondersteunt dit). TLS zelf termineren (rustls/Caddy), niet op een load balancer die geen PQ ondersteunt. Dat moet nog geverifieerd worden voor de Hetzner LB.
- **At rest:** AES-256-GCM. Symmetrische crypto met 256-bit sleutels geldt als PQ-bestendig.
- **Handtekeningen** (audit-log, exports): ML-DSA (FIPS 204), eventueel hybride met Ed25519.
- Grootste risico is "harvest now, decrypt later". Daarom heeft PQ-TLS de hoogste prioriteit.

### 4.3 Onboarding en KvK-check
- Nu: `GET https://free.bedrijfsdata.nl/v1.1/kvk?kvk=…`. Die geeft `name`, `city`, `type` ("Rechtspersoon") en `active`. We accepteren alleen `type == "Rechtspersoon"` en `active == 1`.
- Beperkingen: geen rechtsvorm, geen SBI, geen adres, en geen gedocumenteerde voorwaarden of rate limit. Behandelen als *best effort*, met een fallback naar handmatige review.
- Later: OpenKvK v3 (`api.overheid.io/v3/openkvk/{id}`) geeft `rechtsvormCode`/`rechtsvormOmschrijving`, `sbi` en adres. Achter één `KvkProvider`-trait zetten, zodat we makkelijk kunnen wisselen.

### 4.4 SSO per tenant
- Laravel Rust heeft Google, GitHub en Microsoft (Entra, `MICROSOFT_TENANT`) ingebouwd. Custom OIDC kan via de `social::Driver`-trait.
- De docs configureren providers via env (globaal). Wij hebben **per-tenant config** in de DB nodig (eigen Entra-tenant of eigen OIDC-issuer). Dat moeten we zelf bouwen.
- **Besluit: alleen OIDC, geen SAML.** Google en Microsoft zijn ook OIDC-providers; klanten met een eigen IdP (Okta, Keycloak, Authentik, …) koppelen via een generieke OIDC-driver (issuer-URL + discovery, client-id/secret per tenant).
- Let op: account-linking gaat standaard op geverifieerd e-mailadres. Per tenant moeten we een domein-allowlist toevoegen.
- **Inloggen met Congressus (eigenaar, 2026-12-14).** Congressus is een OAuth2- en OpenID Connect-provider met een eigen discovery-URL per vereniging (`https://<website van de vereniging>/.well-known/openid-configuration`; Congressus-kennisbank, "Introduction: Log in with Congressus"). Een vereniging die Congressus gebruikt, kan die als haar OIDC-uitgever voor iedereen koppelen: bestuur, penningmeester, kascommissie en leden loggen dan in met hun verenigingsaccount, zonder nieuw account. De rollen in OpenCash worden in OpenCash zelf toegekend, niet afgeleid uit Congressus.
  - Inloggen als penningmeester of bestuurslid geeft toegang tot de hele boekhouding (ASVS niveau 3 voor inloggen). Of Congressus meldt dat er met een tweede factor is ingelogd (de `amr`- of `acr`-claim), is nog niet nagelezen; dat bepaalt of OpenCash die rollen een tweede factor laat eisen.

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
- Elke gebruiker logt in via de OIDC-uitgever van de vereniging (bijvoorbeeld Congressus, zie 4.4); toegang via een link zonder account is er niet.
- **Declaratieportaal (eigenaar, 2026-12-14).** Een indiener vult in: de bon of factuur (foto of PDF, verplicht), datum van de uitgave, bedrag, eventueel het btw-bedrag van de bon, de reden of het doel, de commissie, en het IBAN met de tenaamstelling voor de terugbetaling, plus een verklaring dat de kosten voor de vereniging zijn gemaakt. De bon is het bewijsstuk dat de vereniging zeven jaar bewaart (BW 2:10 lid 3). Wil de vereniging btw aftrekken, dan moet de bon aan de factuureisen van Wet OB 1968 art. 35a voldoen; OpenCash waarschuwt als het btw-bedrag of de leverancier ontbreekt. Het IBAN is een persoonsgegeven: alleen de penningmeester ziet het, het staat versleuteld, en het wordt opnieuw gebruikt alleen als de indiener dat kiest. De penningmeester keurt goed of af, met een reden.
- **Uitbetalen:** de penningmeester kiest in de instellingen of OpenCash van goedgekeurde declaraties een SEPA-betaalbestand (pain.001) maakt om bij de bank te uploaden, of dat de penningmeester zelf betaalt. In beide gevallen sluit het bankafschrift de declaratie daarna af.

### 4.8 Rekeningschema op RGS (eigenaar, 2026-12-14)

- Elke grootboekrekening van een vereniging draagt een code uit het Referentie Grootboekschema (RGS). De rapporten voor de jaarrekening en de VPB draaien op die code (en de bovenliggende codes), nooit op het nummer of de naam. De vereniging kiest zelf nummer, naam en vertaling. RGS staat eigen nummering en omschrijvingen toe, zolang de referentiecode zelf niet verandert (referentiegrootboekschema.nl, "Opbouw RGS").
- Een nieuwe vereniging start met een korte standaardlijst van 50 tot 80 rekeningen, samengesteld voor studie- en studentenverenigingen (contributie, sponsoring, subsidies, activiteiten, bar, vooruitontvangen contributie, bestemmingsreserves en dergelijke). RGS 3.9 heeft geen selectie voor verenigingen; deze lijst is ons eigen ontwerp, door de eigenaar nagekeken voor hij uitkomt.
- De penningmeester past het schema aan: elke andere RGS-rekening aanzetten uit de volledige lijst, eigen rekeningen toevoegen onder een RGS-code, hernoemen, vertalen en uitzetten. Rekeningen voor btw, voorraad en vpb verschijnen alleen als de status van de vereniging erom vraagt.
- Wat niet mag: een rekening verwijderen waarop ooit geboekt is (wel uitzetten bij saldo nul), de RGS-code wijzigen nadat een boekjaar met boekingen erop is afgesloten (dan een nieuwe rekening), en samenvoegen anders dan met een overboeking. Geboekte posten veranderen nooit.
- Commissies blijven een dimensie op de boekingsregel, geen eigen rekeningen.
- De btw-rubriek komt van een btw-code per boekingsregel, niet van de rekening: de RGS-koppeling met de omzetbelasting kent de verenigingscodes (zoals contributie) niet.
- Voor de vpb is een vereniging alleen belastingplichtig voor zover zij een onderneming drijft (Wet Vpb 1969 art. 2 lid 8). Of een post bij de onderneming hoort, is een standaard per rekening die per boekingsregel aan te passen is; de RGS-koppeling met de vpb maakt die splitsing niet.
- Elk boekjaar legt vast welke RGS-versie geldt. Bij een nieuwe versie stelt OpenCash de overstap voor het volgende boekjaar voor en bevestigt de penningmeester die.
- De baten en lasten volgen de categoriale indeling (RGS `WBed`-codes); RJ 640 wordt niet aangeschaft.

### 4.9 Boekjaar en bestuursperiodes (eigenaar, 2026-12-14)

- Het boekjaar is het kalenderjaar, tenzij de statuten een ander boekjaar aanwijzen (BW 2:10a). Veel verenigingen lopen van september tot augustus; elke vereniging stelt de begindatum in.
- Een boekjaar duurt twaalf maanden. Alleen bij een wijziging van de statuten is er één overgangsjaar dat korter of langer is. Het bestuur maakt binnen zes maanden na afloop van het boekjaar de balans en de staat van baten en lasten (BW 2:10 lid 2). Voor de vpb geldt het boekjaar als jaar (Wet Vpb 1969 art. 7 lid 4).
- Een halfjaarlijks bestuur verandert het boekjaar niet. Een **bestuursperiode** is een periode binnen het boekjaar met een eigen overzicht en een overdrachtsrapport (stand van de rekeningen, open declaraties, open posten, budgetten per commissie) bij de wissel van bestuur.
- De btw-tijdvakken volgen het kalenderjaar; bij een boekjaar van twaalf maanden dat niet met het kalenderjaar samenvalt, gelden boekjaarkwartalen en -maanden (Uitvoeringsregeling AWR 1994 art. 25 lid 2). OpenCash toont de cijfers per tijdvak dat voor de vereniging geldt.

### 4.10 Bijlagen en documentarchief (eigenaar, 2026-12-14)

- Elke bon, factuur, declaratie en elk bankafschrift komt in één archief per vereniging, te doorzoeken en te filteren op datum, bedrag, tegenpartij, commissie, boekjaar en status (gekoppeld aan een boeking of nog niet).
- PDF's en foto's zijn in de browser te bekijken naast de boeking, zonder te downloaden.
- Een postvak "Nog te koppelen" toont documenten zonder boeking; OpenCash stelt een koppeling voor met een bankregel op bedrag en datum.
- Een document dat bij een geboekte post hoort, is niet te verwijderen zolang de bewaarplicht loopt (BW 2:10 lid 3). Documenten staan versleuteld onder de sleutel van de vereniging.
- Tekstherkenning (bedrag, datum en leverancier van een bon aflezen) draait alleen op onze eigen servers; een document gaat nooit naar een externe dienst.

### 4.6 Regels van Belastingdienst en andere instanties ("rules as code")
- Bronnen, nog uit te zoeken: **SBR / Nederlandse Taxonomie (XBRL)** is machineleesbaar en zou een kandidaat zijn voor de codegenerator. Daarnaast BTW-tarieven en vrijstellingen (verenigingen zijn vaak (deels) vrijgesteld), VPB-regels voor verenigingen en stichtingen, en het RJ 640 model voor organisaties zonder winststreven.
- Aanpak: de regels als versiebeheerde data (YAML/JSON per jaar) en een **build-time codegen** naar Rust-types en validaties. Elke regel krijgt een bronverwijzing en een geldigheidsperiode.

### 4.7 BTW-status van de vereniging (concept)
- De eigenaar wil dat de vereniging aangeeft of ze een BTW-nummer heeft. Zonder BTW-nummer zijn er geen BTW-aangiftes.
- Voorstel: vragen bij de **onboarding**, met "Nee / weet ik niet" als veilige standaard, en later aanpasbaar in de **instellingen**. Verenigingen worden vaak pas later BTW-plichtig, bijvoorbeeld door een kantine of sponsoring. Een wijziging krijgt een ingangsdatum, zodat oude boekingen kloppen.
- Het is meer dan ja/nee:
  - KOR: wel geregistreerd, maar geen aangifte.
  - Btw-id en omzetbelastingnummer zijn verschillende nummers.
  - Aangifteperiode: kwartaal of maand. Een jaaraangifte staat voor een vereniging nooit open (bron: fiscale vendoring, `docs/rules-as-code.md`).
  - Een vereniging is ondernemer door wat ze doet, niet door een inschrijving (Wet OB art. 7). Ze kan dus btw-plichtig zijn zonder btw-nummer.
  - Gedeeltelijke vrijstelling.
- **VPB-plicht staat los van de BTW.** Geen BTW-nummer betekent niet dat er geen enkele aangifte is.
- Het btw-id controleren kan via EU VIES (onderzoek loopt).
- **Andere pakketten** (`docs/research/btw-onboarding.md`): bijna allemaal regelen ze de BTW in de instellingen, niet bij de aanmelding. Alleen Davilex vraagt het in de wizard. AFAS is het duidelijkste model: btw-plichtig of vrijgesteld, met een reden (KOR of vrijgestelde activiteiten). BTW-functies blijven verborgen tot de status btw-plichtig is.
- **Besloten (eigenaar, 2026-12-14):**
  - Bij de aanmelding één optionele vraag ("Doet jullie vereniging btw-aangifte? Ja / Nee / Weet ik niet"), die de aanmelding niet blokkeert.
  - In de instellingen een status met ingangsdatum, nooit binnen een periode waarvoor al aangifte is gedaan.
  - De VIES-controle geeft een waarschuwing, maar blokkeert niet.

## 5. Integraties

| Koppeling | Doel | Aandachtspunt |
|---|---|---|
| Mollie | Contributie-/ticketbetalingen binnenhalen en automatisch boeken | Webhooks via de queue. OAuth (Mollie Connect) per tenant. |
| Congressus | Leden, contributiefacturen en SEPA-incasso | Congressus beheert de machtigingen en maakt het incassobestand; de vereniging uploadt dat zelf bij de bank. OpenCash maakt nooit een incassobestand: het leest de incassobatch en storno's van het bankafschrift en koppelt ze aan de Congressus-facturen. |
| Bankafschriften | **Eerst handmatige upload** van het exportbestand van elke bank die een rekening voor verenigingen aanbiedt; per bank wordt het formaat in Rust gebouwd: camt.053 waar de bank het biedt, MT940 waar niet (bunq heeft geen camt.053; de Volksbank biedt geen MT940 meer). Alleen rekeningen op naam van de vereniging, geen privérekening van een bestuurslid. Een lezer wordt alleen gebouwd tegen een gepubliceerde formaatbeschrijving, nooit tegen voorbeeldexports; CSV wordt daarom niet gebouwd. In scope: ABN AMRO, ING, Rabobank, de Volksbank (ASN, SNS, RegioBank), Triodos, bunq (zodra bunq een MT940-beschrijving levert) en Qonto (eigenaar, 2026-12-14). Alleen de penningmeester van de vereniging importeert. | PSD2-koppeling komt pas later (besluit 2026-12-14), via een partij met vergunning. |
| KvK | Rechtspersoon-check bij aanmelding | Zie 4.3. |

## 6. Besluiten (eigenaar, 2026-12-14)

- **Licentie:** AGPL-3.0-only, copyright OpenHospi. Een OSI-licentie mag verkoop niet verbieden; AGPL dwingt dat elke gehoste of aangepaste versie zijn bron publiceert. Bijdragen via een CLA, zodat dual licensing mogelijk blijft.
- **SSO:** alleen OIDC, geen SAML.
- **Alleen verenigingen:** geen stichtingen, BV's of andere rechtsvormen. De boekhouding van een stichting werkt anders: er zijn geen leden en geen contributie. Doelgroep zijn vooral studie- en studentenverenigingen.
  - Gevolg voor de KvK-check: het gratis endpoint zegt alleen "Rechtspersoon" en kan een vereniging dus niet van een stichting of BV onderscheiden. Tot OpenKvK (met `rechtsvormOmschrijving`) wordt dat niet gecontroleerd. Dat is in lijn met het eerdere besluit.
  - Een vereniging met beperkte rechtsbevoegdheid ("informele vereniging") hoeft niet ingeschreven te staan bij de KvK. Die mag ook meedoen, zonder KvK-check. Bij de aanmelding is "geen KvK-nummer" een expliciete keuze; een ingevuld KvK-nummer wordt altijd gecontroleerd.
- **Fiscale scope: BTW, VPB en de jaarrekening.** Loonheffingen, kansspelbelasting en ANBI vallen erbuiten. Studieverenigingen hebben bijna nooit personeel, een loterij is incidenteel en gaat op een gewone grootboekrekening, en een vereniging is vrijwel nooit een ANBI.
  - Idee voor later: vrijwilligersvergoedingen per persoon per jaar bijhouden, met een waarschuwing bij het wettelijke maximum.
- **Meertalig: Nederlands en Engels, later mogelijk Duits.** Elke tekst in de app en op de website loopt via vertalingen; een nieuwe taal is nieuwe vertaalbestanden, geen aanpassing per scherm. Nederlands is de standaard; elke gebruiker kiest zelf een taal. Laravel for Rust 0.3 heeft geen eigen vertaalsysteem (de validatiemeldingen zijn vaste Engelse teksten), dus de opzet is een ontwerpkeuze.
- **Geen verdere juridische controles van bronnen:** RJ 640 wordt niet aangeschaft, en de voorwaarden van de KvK-bron, bedrijfsdata.nl, EUR-Lex en VIES worden niet verder nagelezen (eigenaar, 2026-12-14). De jaarrekening volgt BW Boek 2 en de bronnen van de Belastingdienst.
- **ASVS 5.0:** niveau 2 als basis, niveau 3 voor sleutelbeheer en versleuteling, voor inloggen en sessies, en voor de scheiding tussen verenigingen en de beheerder met een logboek dat niet te vervalsen is.
- **Bankimport werkt met een lijst "Te verwerken":** een geïmporteerde regel wordt pas geboekt als de penningmeester hem verwerkt. OpenCash stelt per regel een boeking voor (een openstaande factuur, een Congressus-factuur of incassobatch, een Mollie-uitbetaling, of een regel die eerder hetzelfde werd verwerkt), die met één klik wordt bevestigd. Het scherm toont het banksaldo, het saldo in de boekhouding en het verschil met het aantal open regels. Een periode of boekjaar sluit pas als de lijst leeg is; een regel die echt niet te plaatsen is, gaat met een waarschuwing naar de tussenrekening "Nog te verwerken", zodat de balans altijd met het afschrift klopt.
- **E-facturen (UBL / Peppol) inlezen:** niet nu, wel later (backlog).
- **Bank: eerst handmatig.** De app moet eerst zelfstandig werken, met een handmatige upload van bankafschriften. De PSD2-koppeling is voor later.
- **Alleen rapporteren, niet indienen:** OpenCash maakt de overzichten en cijfers voor de BTW- en VPB-aangifte, maar dient niets in bij de Belastingdienst. Er komt dus geen koppeling met Digipoort/SBR.
- **Altijd gratis:** geen abonnementen of betaalde plannen, nooit. OpenCash wordt gefinancierd met donaties. Mollie is er dus alleen voor de betalingen van verenigingen zelf, niet voor onze eigen facturatie.
- **Specificaties zijn het orakel:** alle bronnen (wet- en regelgeving, Belastingdienst/SBR, security/OIDC/PQC, integratie-API's, Laravel for Rust docs) worden gevendord onder `docs/specs/`, gepind in `docs/VERSIONS.md`.

## 7. Open vragen

1. ~~Zero-knowledge?~~ Besloten: optie B. Nog open: wie de sleutelhouders zijn, Shamir of HSM, welke velden versleuteld worden, de regels voor break-glass, en wat er met de data gebeurt als een vereniging vertrekt (zie het onderzoek).
2. ~~Welke rechtsvormen?~~ Besloten: alleen verenigingen, ook zonder KvK-inschrijving (dan zonder KvK-check).
3. ~~Eigen bankrekening per commissie?~~ Besloten: nee. Een commissie is een kostenplaats; alle rekeningen zijn van de vereniging.
4. ~~Aangiftes indienen?~~ Besloten: alleen rapporteren, niet indienen.
5. ~~SAML nodig?~~ Besloten: alleen OIDC.
6. ~~Beta-status van Laravel Rust?~~ Besloten: geaccepteerd, zonder extra regels bovenop de gewone omgang met afhankelijkheden.
7. ~~Back-ups?~~ Besloten: versleutelde back-ups in twee Hetzner-locaties, Duitsland en Helsinki (Finland). Bewaarplicht 7 jaar volgens BW 2:10 en AWR art. 52. Open: de tekst van de verwerkersovereenkomst met de verenigingen.
8. ~~BTW-status bij aanmelding?~~ Besloten: optioneel bij de aanmelding (Ja / Nee / Weet ik niet), later te wijzigen in de instellingen met een ingangsdatum (zie 4.7).
9. ~~Prijsmodel?~~ Besloten: altijd gratis, gefinancierd met donaties via Open Collective, beheerd door Stichting OpenHospi zelf. Open: een independent collective vraagt een eigen bankrekening van de stichting; zonder die rekening kan alleen een fiscal host het geld beheren.
10. ~~Taal?~~ Besloten: Nederlands is de standaard en elke gebruiker kiest zelf een taal. Open: wanneer komt Duits?
