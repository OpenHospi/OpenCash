<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# OpenCash architecture (draft)

> Status: the requirements are still being gathered. The official sources decide; this file records what is decided and what is built. The open questions are in section 7, and [docs/README.md](README.md) lists the other documents.

## 1. Product

OpenCash is bookkeeping software as a service at opencash.nl for Dutch verenigingen, mainly studie- en studentenverenigingen with commissies. It is never for stichtingen, BVs, other legal forms, ZZP'ers or eenmanszaken, and it serves the Dutch market only. It is free forever, financed by donations, and runs at Hetzner in the EU. The platform admin can never read a vereniging's bookkeeping (4.1).

## 2. Stack and hosting

Server facts are in [deploy/hetzner/README.md](../deploy/hetzner/README.md), version pins in [VERSIONS.md](VERSIONS.md).

| Part | Choice | Note |
|---|---|---|
| Framework | Laravel for Rust, crate `laravel-rust` 0.4 (Laravel CLI 0.5.5 scaffold) | Beta: pinned, each upgrade its own change. |
| Frontend | Inertia v3, React 19, TypeScript, Tailwind 4, shadcn/ui on Base UI, Vite Plus | Server-side rendering of the first page. |
| Public site | The same app, own layout (#398): home, Functies, Prijzen, Veiligheid en privacy, Over, Contact, `/juridisch/*` | Prijzen shows each integration's cost at its provider with source and check date (#1169). Veiligheid en privacy answers the penningmeesters' questions, each with a link to its section of the manual page `veiligheid-en-privacy`, which links on to this document; every claim rests on this document, the operations docs or a test, and the page names only Germany, the manual the cities (owner, 2026-12-21; #1379). `/juridisch/*` renders the privacy statement, verwerkersovereenkomst, `ACCESSIBILITY.md` and `SECURITY.md` from their files. Per-page title, description and canonical; `sitemap.xml`, `robots.txt`, `/.well-known/security.txt` (RFC 9116). The footer shows the stichting's name, KvK number, city and e-mail from `OPENCASH_*` (BW 3:15d lid 1, Handelsregisterwet 2007 art. 27 lid 1 onder b). |
| Database | PostgreSQL 18, TLS only | Row-level security per vereniging (4.1). |
| Queue | `QUEUE_CONNECTION=database` (`jobs`, `failed_jobs`) | A general worker, a Congressus worker running one job at a time, and `schedule:run`. A job that fails for good waits in `failed_jobs` until the team retries it; `queue:flush --hours=168` drops what failed over a week ago, daily (#519). |
| Hosting | Hetzner Cloud, Falkenstein (FSN1) | App server CAX21: app, workers, PostgreSQL, backups (owner, 2026-12-17). OpenBao server CAX11: OpenBao alone (owner, 2026-12-19, #367). Private network `opencash`. |
| Files | Documents and kept bank files on the app server's disk, encrypted per vereniging | Moving them to Object Storage is #1167. Backups go to Object Storage in Nuremberg (NBG1). |
| Alerts | Mail to `ops@opencash.nl`, a Google Group of the team (owner, 2026-12-17) | A failed unit mails only the server, unit and time. `.github/workflows/uptime.yml` checks `https://opencash.nl/up` every 15 minutes and opens "opencash.nl is down" after three failures. |
| Errors and traces | Sentry, organisation `stichting-openhospi`, EU region (`de.sentry.io`) | Every 5xx of a handler, command or job, caught panics included, goes through the framework reporter with only type, status and stack frames (`tests/it/sentry.rs`). A CSP report sends only the directive and blocked origin (#467). Traces go through `src/telemetry.rs` with the route template only (`tests/it/traces.rs`); Sentry's tracing layers stay off because the `LogLayer` forwards every log line. Problem reports (owner, 2026-12-20; #1229): a member reports a problem in the app ("Probleem melden" in the user menu) through Sentry user feedback with a masked screenshot: while the form is open the page masks everything not marked `data-feedback-safe`, so only the app chrome shows, and there is no name or e-mail field (#1229, #1237). A new production error in `opencash-server` or `opencash-frontend` opens a GitHub issue labelled `sentry` through Sentry's GitHub integration; neither client sends an error's text or breadcrumbs. user feedback never does, and becomes an issue only by hand after someone read it. Runbook: `docs/operations/sentry.md`. |
| Docs site | docs.opencash.nl, VitePress in `docs-site/` on GitHub Pages | `.github/workflows/docs.yml`. |

## 3. Overview

```mermaid
flowchart TB
  accTitle: The servers and what they talk to
  people["Members, bestuur, penningmeester, OpenCash team"] --> nginx
  subgraph app["App server (CAX21, FSN1)"]
    nginx["nginx: TLS 1.3, X25519MLKEM768"] --> web["OpenCash binary<br/>opencash.nl: site<br/>app.opencash.nl: app<br/>admin.opencash.nl: dashboard<br/>queue:work and schedule:run"]
    web --> db[("PostgreSQL 18, RLS per vereniging<br/>users opencash and opencash_admin")]
    web --> files[("Documents on disk<br/>encrypted per vereniging")]
  end
  web -->|"private network, TLS 1.3"| openbao["OpenBao server (CAX11, FSN1)<br/>Transit key per vereniging"]
  app -->|"nightly, encrypted"| backups[("Object Storage NBG1<br/>backups")]
  web --> ext["External services<br/>free.bedrijfsdata.nl, each vereniging's OIDC issuer,<br/>Mollie, Congressus, Ponto Connect, Recommand,<br/>Google Workspace (admin sign-in, mail), Sentry EU"]
```

One Laravel for Rust binary serves `opencash.nl` (public site and, until #1243 lands, the app) and `admin.opencash.nl` (admin dashboard, database user `opencash_admin`, 4.1). The workers and the scheduler run the same binary. OpenBao runs alone on its own server, reached only over the private network. Backups leave for Object Storage nightly (4.11).

**Hosts (owner, 2026-12-20; #1243).** The vereniging's app has its own host, `app.opencash.nl` (`APP_URL`); the public site is on `opencash.nl` (`SITE_URL`) and the admin on `admin.opencash.nl` (`ADMIN_HOST`), all three answered by the one binary through domain route groups. No redirects: each host answers 404 to the others' paths. Over https the session cookie is `__Host-` and host-only on its own host, links between the hosts come from configuration, and the passkey RP ID is `SITE_URL`'s host, `opencash.nl`, so one passkey works on every host. A server other than a local one refuses to start without `SITE_URL`.

**Security headers (#428).** Every response carries a CSP with a nonce per request: scripts only with that nonce (`'strict-dynamic'`), `object-src` and `base-uri` `'none'`, `frame-ancestors 'none'`, `form-action 'self'`, otherwise the own host plus Sentry's EU region. Inline styles are allowed for React, Base UI and the Inertia progress bar (ASVS 5.0 3.4.3, 3.4.6). A response with its own policy, such as a document, keeps it. Debug mode sends the policy report-only for Vite; the Playwright journeys run without debug. nginx sets HSTS, the framework `nosniff` and `X-Frame-Options`.

## 4. Core decisions

**Build order (owner, 2026-12-15, 2026-12-18, 2026-12-19).** This document describes more than the first release. Milestones set only the build order, and each part is built in full. There is no pilot: OpenCash goes live for every vereniging when every milestone is done.

1. **v0.1.0, the core:** sign-in, a vereniging with its boekjaar, chart of accounts and kostenplaatsen, and entries that always balance, encrypted per vereniging.
2. **v0.2.0:** bank statements, declaraties, the begroting, reports, the kascommissie, a full export, signup with review (4.3), Mollie, the Congressus API, fixed assets and payments to people.
3. **v0.3.0:** what follows, such as more banks.

**People decide, OpenCash reminds (owner, 2026-12-15).** OpenCash refuses only where the law or double entry requires it, such as an unbalanced entry or a change to a posted one. Everything else is a warning the user overrides with a reason, which goes into the audit log. People tick checklists, and nothing closes by itself.

### 4.1 The admin never reads a vereniging's books

**Admin host (#366).** The dashboard runs on `admin.opencash.nl` (`ADMIN_HOST`, required outside local and testing), where every app page is 404; `opencash.nl` has no admin routes. Locally without `ADMIN_HOST` it lives under `/admin`, with Google's return at `/auth/google/callback` (owner, 2026-12-17). The session cookie has no `Domain`, and the app refuses `SESSION_DOMAIN` (RFC 6265 5.3).

**Admin database user.** Admin requests connect as `opencash_admin` (`DB_ADMIN_URL`), with no right on bookkeeping, document or key tables, and use OpenBao only to open a signup's contact under the platform key `signup-contacts` (4.3). It reads the views `admin_verenigingen` (name, status, signup and KvK metadata, the sealed signup contact, counts), `admin_document_storage`, `admin_questions` (4.3), `admin_takeover_requests` (4.3) and `admin_logos` (4.3); it reads and inserts `admin_audit_records`, `admin_audit_reasons` and `admin_notices` (4.13). The views run as the owner, whose policies show all rows only while `session_user` is `opencash_admin`. `admin_document_storage` (#1165) gives documents and encrypted bytes per vereniging and boekjaar; the Opslag page flags a row above 5 times the median for a look, never an action (`tests/it/admin/storage.rs`).

**Admin audit and suspension.** `admin_audit_records` is an append-only hash chain (ASVS 5.0 16.4.2) of ids, with the Google `sub` as actor and the roles `support`, `bestuur` and `schedule`. Only the stichting's `bestuur` suspends: a trigger sets `suspended` in the same transaction and a lift restores `active` or `pending` (#472); a rejected vereniging is not suspended. The reason (1 to 500 characters) sits in `admin_audit_reasons` outside the chain, so the owner can erase it (AVG art. 17, #490). A suspended vereniging reads and exports but changes nothing (#745). A trigger copies each decision into the vereniging's `decision_notices`, which the app shows and mails to the bestuur (#745, #556). Only the scheduled exit deletion writes `key_deleted` (#760, 4.11).

**Row-level security.** Each tenant table has `vereniging_id` and a policy on `current_vereniging()`, set per request or job by `VerenigingId::scope`; without it a query returns nothing. Roles (`database/roles.sql`, #363):

- `opencash_owner` owns every object and runs migrations (`DB_MIGRATIONS_URL`, only in the migrating deploy step).
- `opencash`, the app, reads and writes rows only, so an app bug cannot drop a policy, disable a trigger or replace a function. Functions have a fixed `search_path`; temporary tables are refused (ASVS 5.0 13.2.2).
- `opencash_admin`, above; `opencash_rekey` rewrites ciphertext during a key replacement (#355).

`FORCE ROW LEVEL SECURITY` holds the owner too. The app refuses a superuser, `BYPASSRLS`, owner or owner-member connection. Tests run as `opencash` (`src/testing.rs`).

**No support access (owner, 2026-12-15).** The team has no path into a vereniging's books, not even temporary or with consent; the penningmeester shares their own screen.

**Option B (owner, 2026-12-14).** Per-vereniging AES-256 keys wrapped by self-hosted OpenBao, usable by the app, never by admins ([research/tenant-data-protection.md](research/tenant-data-protection.md)). Zero-knowledge is rejected: background jobs write while nobody is signed in.

**Encrypted (owner, 2026-12-15).** Descriptions, memo texts, account, kostenplaats and counterparty names, IBANs, every person field, documents, the btw-id (#554) and integration secrets. Blind indexes only on IBAN, invoice number, member number, e-mail address and a Mollie payment's match key (owner, 2026-12-18, #61; 5.1); a second e-mail index under an OpenBao key finds the account at sign-in (#122, 4.4). Amounts (`bigint` cents), dates, ids and status stay plaintext so the database checks the balance. Search decrypts one boekjaar and filters it, next to the boekjaar choice (owner, 2026-12-16). A queued job never carries decrypted tenant data (#149); the exit confirmation is the one mail queued after its key is gone (#494, `tests/it/leaving.rs`).

**Keys (#122).** Transit key `vereniging-<id>` (`aes256-gcm96`, not exportable) wraps one 512-bit data key from `transit/datakey/wrapped`: AES-256-GCM field key plus blind-index HMAC key. `data_keys` holds only the wrapped key. Each field starts with an algorithm byte (1 = AES-256-GCM, random 96-bit nonce) and binds vereniging, table, row and column as associated data (`aws-lc-rs`). OpenBao down means 503. `keys:rotate` rewraps; `keys:replace` re-encrypts in batches of 100 with the old key in `data_keys.retiring`, through `opencash_rekey` only (#150, #355).

```mermaid
sequenceDiagram
  accTitle: How the app unwraps a vereniging's data key
  participant A as App (request, command or job)
  participant D as PostgreSQL
  participant B as OpenBao Transit
  A->>D: read data_keys.wrapped for the vereniging
  A->>B: "decrypt with vereniging-<id>"
  B-->>A: 512-bit data key
  A->>D: read encrypted fields and blind indexes
  A->>A: open fields with AES-256-GCM (first half)
  A->>A: compute blind indexes with HMAC (second half)
  Note over A: The key is forgotten when the request, command or job ends
```

**OpenBao (owner, 2026-12-15, 2026-12-19; #367).** One instance on its own server, so no single server or disk copy holds the database and the unseal key. It unseals itself with a static key held only there, listens only on the private network for the app server, and its key never enters a backup; whole-server snapshots stay off. Setup and runbook: [operations/openbao.md](operations/openbao.md); network and TLS: [deploy/hetzner/README.md](../deploy/hetzner/README.md). Only the owner holds root there and the recovery key, kept offline in two places; losing all makes the data unreadable. Root there reaches the keys. Recorded deviations from ASVS 5.0 level 3 (owner, 2026-12-15): 13.3.1, because Hetzner offers no HSM or KMS and the service must come back by itself after a restart (no HSM is planned); 13.3.3, because the app decrypts fields itself with keys held briefly in memory, as a call to the key service per field would make every page depend on many requests. No recovery key per vereniging (owner, 2026-12-15): a new bestuur uses 4.3, and the export (4.11) remains.

### 4.2 Post-quantum

- **In transit:** TLS 1.3 with X25519MLKEM768 (RFC 10024) first, then secp384r1, X25519, secp256r1: rustls's aws-lc-rs provider with `prefer-post-quantum`, guarded by `scripts/checks/post-quantum.sh` and `tests/it/tls.rs`. nginx, PostgreSQL and OpenBao offer it too. `scripts/checks/production-tls.sh` requires X25519MLKEM768 in the handshake to `opencash.nl` and `app.opencash.nl` with OpenSSL 3.5 on `ubuntu-26.04`, offering X25519 beside it as a browser does: after every deploy (`deploy.yml`, which then fails) and daily (`uptime.yml`, which opens "opencash.nl TLS without X25519MLKEM768"), so the Veiligheid page may claim it (owner, 2026-12-21; #1379). Exception (owner, 2026-12-16, 2026-12-20): Ponto (Isabel) and the vereniging's Peppol provider (5.3) set their own TLS, classical only, and OpenCash's Isabel client certificate signs classically.
- **At rest:** AES-256-GCM. Documents are encrypted before storage (`tests/it/documents.rs`, #47). 256-bit symmetric keys count as post-quantum safe. Exception (owner, 2026-12-17): GnuPG encrypts the backups with AES-256 in OCB mode (RFC 9580 5.13.4), as it has no GCM; both are AEAD modes of AES-256.
- **No own signatures (owner, 2026-12-15).** The audit log is a hash chain and the export carries check totals. A future OpenCash signature is ML-DSA (FIPS 204), perhaps hybrid with ECDSA P-384, never Ed25519 (OWASP Post-Quantum Cryptography Cheat Sheet).
- **Audit chain (#125).** A trigger numbers `audit_records` per vereniging (`seq`) and sets `hash = sha256(previous hash || jsonb of the record)`, locking the vereniging's row so concurrent writers form one chain; a unique `(vereniging_id, seq)` refuses a fork. Another trigger refuses `UPDATE`, `DELETE` and `TRUNCATE`. Records hold ids without foreign keys to people, so personal data stays erasable. `audit:verify <vereniging>` reports the first broken link. Without an external anchor, the table owner removing the last record or recomputing the tail goes unnoticed.
- "Harvest now, decrypt later" is the main risk, so post-quantum TLS comes first.
- **Sign-in signatures (owner, 2026-12-15).** Others' classical signatures are an exception: RS256 on an issuer's ID token and ES256 from a passkey, deprecated after 2030 and disallowed after 2035 (NIST IR 8547 4.1.1, Table 2). OpenCash only verifies them; the allowed algorithms are in 4.4 (#80).

### 4.3 Onboarding and the KvK check

**Decided (owner, 2026-12-14).** A new vereniging starts at once as `pending`. What reaches third parties waits for a person of the OpenCash team, who reviews from metadata only (4.1) within 1 working day. The server enforces every status (ASVS 5.0 8.3.1).

```mermaid
stateDiagram-v2
  accTitle: The states of a vereniging's application
    [*] --> pending: passkey created at step 3
    pending --> active: team approves
    pending --> rejected: team rejects with a reason
    rejected --> active: bezwaar upheld
    pending --> suspended: bestuur of the stichting suspends
    active --> suspended: bestuur of the stichting suspends
    suspended --> pending: suspension lifted
    suspended --> active: suspension lifted
    rejected --> [*]: deleted after 30 days read-only
```

- **Signup open or closed (owner, 2026-12-20; #1159).** Any admin role switches "Aanmelden open"; a new database starts closed. Each change is an `admin_audit_records` row and a trigger sets `platform_settings`. Closed, `/aanmelden` shows "Binnenkort" and refuses other requests with 403; invitations, sign-in and takeover keep working.
- **The wizard (#63, #573).** `/aanmelden` has three steps. Step 1 looks up the KvK number at `free.bedrijfsdata.nl/v1.1/kvk` (5 s timeout); it passes only when an item with that `coc` has `type == "Rechtspersoon"` and `active == 1`. Any other answer, an outage included, goes to review and never stops the signup. "Verder zonder KvK-nummer" skips it (owner, 2026-12-14). Step 2 asks name, kind, city, the boekjaar start without a default (4.9), btw-plicht and the vereniging's general e-mail address ("Algemeen e-mailadres van de vereniging", such as `bestuur@`; #1252) (4.11); without KvK a description and an https link. Step 3 asks the applicant's name, address and bestuur role, the e-mail code (4.4), acceptance of the verwerkersovereenkomst (4.13), then the passkey, which founds the vereniging in one transaction with the applicant as first penningmeester. `signups` keeps the review metadata; the team gets one mail at `ADMIN_NOTIFY_ADDRESS` (#722). The applicant's name and e-mail address and the general e-mail address go into `signup_contacts` as one Transit ciphertext under OpenBao's platform key `signup-contacts`, never under the vereniging's key, with the vereniging's id inside so it opens only on its own row. The app only inserts it; the admin reads it through `admin_verenigingen` and the review page shows it as Aanvrager, each opening in the admin audit as `vereniging_viewed` (owner, 2026-12-21, #1394; privacyverklaring 1.1). It goes with the applicant's account (a cascading foreign key) and with the vereniging (4.11). No ID copy, no captcha.
- **Pending (#558, #759).** A pending vereniging does all internal work and invites its bestuur roles. Other invitations, Mollie, the Congressus API and most mail open on approval; `MailKind` lists the mail a pending vereniging sends (#778).
- **Signed KvK extract (owner, 2026-12-18; #726).** After signup a bestuurslid or the penningmeester may upload a sealed extract, at most 90 days old, from a card on the overview. `crates/opencash-pades` verifies the PAdES seal in memory (ETSI EN 319 142-1) against the vendored Dutch trusted list (ETSI TS 119 612), within fixed decoding limits (ASVS 5.0 5.2.3). A vereniging met volledige or beperkte rechtsbevoegdheid passes; a coöperatie, OWM or vereniging van eigenaars does not. A pass that names the uploader as bestuurder moves the signup to the front of the queue; it never activates. Only result fields are kept, never the PDF or bestuurders' names (AVG art. 5 lid 1 onder c). OpenKvK is dropped.
- **Never an automatic rejection.** A check approves or routes to review (owner, 2026-12-14).
- **Review (#556).** Support and the stichting's bestuur approve, ask one question (500 characters, answered once in 2000) or reject with a fixed reason. Each decision is an admin audit row and a trigger sets the status. Rejection sets `leaves_on`, gives 30 days read-only for export and bezwaar, then deletes as on exit (4.11). A bezwaar is a reply to support@opencash.nl, decided by the stichting's bestuur with four eyes; while it runs nothing is deleted (#840).
- **Rejected applications (owner, 2026-12-15).** Name and address go 30 days after the final decision, the decision within 12 months (AVG art. 5 lid 1 onder e).
- **One administration per KvK number (owner, 2026-12-18; #573).** A second signup stops at step 1 on `/aanmelden/in-gebruik` and creates nothing.
- **A KvK number later (owner, 2026-12-20; #1205).** A vereniging that signed up without one requests it once under Instellingen, Vereniging (penningmeester and bestuursleden only), while it has none and no request is open. OpenCash looks the number up as at step 1 and refuses one the source does not know or another administration holds; an inactive number or one without legal personality may be requested, and the review sees that result. The request (`kvk_number_requests`) keeps number, result, registered name and place and who asked, audited by id. The number counts only once support or the stichting's bestuur approves it in the Aanmeldingen queue (`admin_kvk_number_requests`), whose trigger refuses a number taken in the meantime; a rejection carries a reason the vereniging sees and may be followed by another number. Both decisions go by mail (`decision_notices`) to the bestuur and the general e-mail address; a passing extract for the requested number moves the request up the queue.
- **Takeover (owner, 2026-12-18; #557).** A new bestuur normally invites itself (4.9). Only when no role holder is left or answers does someone request a takeover at `/overname` with a passing extract that names them as bestuurder. Every role holder gets a mail and may object for 14 days (336 hours); the stichting's bestuur then approves and the app sends the normal penningmeester invitation. Without KvK registration, through support@opencash.nl. The team never grants access itself.
- **Limits (owner, 2026-12-15).** `SIGNUP_LIMIT_PER_ADDRESS=3` per IP (IPv6 per /64) per 24 hours and `SIGNUP_LIMIT_PER_DAY=200` (ASVS 5.0 2.4.1).
- **Review team (owner, 2026-12-15).** At least two volunteers of Stichting OpenHospi with a signed confidentiality statement (AVG art. 28 lid 3 onder b), signing in as in 4.4; nobody reviews their own vereniging.
- **Aan de slag (owner, 2026-12-18; #585).** After approval the penningmeester sees a checklist whose steps tick themselves from the data; only "Overslaan" is stored.
- **Logo (owner, 2026-12-19; #992).** PNG, JPEG or WebP up to 2 MB, re-encoded to a 256 px lossless WebP (ASVS 5.0 5.2.1). Members see it at once; the sign-in page shows it only after the team approves it through `admin_logos`.

### 4.4 Sign-in

**Decided (owner, 2026-12-14, revised 2026-12-18 #707 and 2026-12-19 #812).** One sign-in screen for everyone: "Inloggen met passkey" and an e-mail field. No passwords, no SAML, no magic link or e-mail code login (ASVS 5.0 6.3.6), no TOTP. OpenCash registers no platform-wide Google or Microsoft app.

```mermaid
sequenceDiagram
  accTitle: E-mail-first sign-in
    participant B as Browser
    participant O as OpenCash
    participant I as Issuer of the vereniging
    B->>O: POST /sign-in (e-mail address)
    O->>O: look up the domain only
    alt domain proven by a vereniging
        O-->>B: redirect with state, nonce, PKCE S256
        B->>I: authorize
        I-->>B: code and iss
        B->>O: callback
        O->>I: token and JWKS
        O->>O: check signature and claims, find account by iss plus sub
    else any other address
        O-->>B: /sign-in/methods
        B->>O: passkey assertion, or a vereniging from /sign-in/verenigingen
    end
    O-->>B: new session id
```

- **The lookup.** The field looks up only the domain. A domain a vereniging proved with a TXT record `_opencash.<domein>` routes to its issuer; public mail domains never route, and a partial unique index lets one vereniging prove a domain. Every other address gets the same `/sign-in/methods` page (ASVS 5.0 6.3.8). "Inloggen via je vereniging" searches approved verenigingen with an issuer through `sign_in_verenigingen()` (id, name, city). The encrypted cookie `opencash_vereniging` (400 days) remembers the last one.
- **Issuers (#45).** Each vereniging registers its own issuer in `issuers`: Congressus, Microsoft Entra, Google Workspace or any generic OIDC issuer. The penningmeester of an active vereniging connects it; the client secret is encrypted with the vereniging's key. `src/oidc.rs` is OpenCash's own relying party, because laravel-rust 0.4 social login sends no `nonce` and skips the signature check: discovery with an exact `issuer` match (OIDC Discovery 1.0 4.3), code flow with PKCE S256, `state`, `nonce`, `client_secret_basic`, the `iss` response parameter (RFC 9207), and checks of signature, `iss`, `aud`, `azp`, `exp`, `iat`, `nonce` and `sub` (OIDC Core 1.0 3.1.3.7).
- **Algorithms (#80, 2026-12-17).** Per issuer the intersection of its advertised algorithms with RS256, PS256, ES256 and ES384 is stored; HS* and `none` are always refused, and keys come only from the stored `jwks_uri` (RFC 8725 3.1). Recorded deviation from ASVS 5.0 11.2.3: RSA from 2048 bits until NIST deprecates it after 2030 (NIST IR 8547), as OIDC Core requires RS256; upstream report #335.
- **SSRF guard.** https to a hostname only, no redirect, no proxy, no non-public address checked in the resolver that connects, 5 s, 64 KiB.
- **Congressus (owner, 2026-12-14).** Each Congressus website is its own issuer; the vereniging creates a confidential OpenID Connect app. Scopes `openid email profile`, plus `bank` only for IBAN prefill (4.5). Congressus always sends `amr` `["pwd"]`. OpenCash reads no groups or roles from Congressus (owner, 2026-12-19; #1056).
- **Revocation (#477, #1348, #1357).** OpenCash keeps the refresh token encrypted and refreshes every token unchecked for 240 s; `invalid_grant` ends every session and MCP grant of that user. Google gives a refresh token only for `access_type=offline` and only at the first code exchange (Google, "OpenID Connect", "Refresh tokens"), so only the fresh sign-in an MCP consent asks sends `access_type=offline` with `prompt=login consent`, and its refresh token is kept; an ordinary Google sign-in shows no consent screen and keeps none. A generic issuer is asked `offline_access` when it lists it. The refresh token is kept past the 8-hour sign-in while the user has an MCP grant. An issuer that has not confirmed the user for 8 hours, because it does not answer or answers an error, ends every session and MCP grant of that user: an outage revokes, it does not pause (ASVS 5.0 7.4.2). Removing the issuer ends, at the next check, the sessions and MCP grants of every user whose refresh token an MCP grant keeps; after a replacement the new issuer cannot confirm the old refresh tokens, so those end within 8 hours. Without a refresh token the web session runs its time (owner, 2026-12-18); an MCP grant of that user ends with it (4.15).
- **The issuer decides for a domain member (owner, 2026-12-21; #1350).** For a user a proven domain's switch let in, who holds no role, the issuer's word decides access, with a passkey too. `users.issuer_confirmed_at` records when the issuer last vouched: an issuer sign-in, a re-authentication there, or a refresh it answered. A passkey signs such a user in only within 8 hours of it (`ISSUER_CONFIRMATION`; owner, 2026-12-21), and the sign-in screen says "Log eerst in via je vereniging" after that. While such a user has a passkey, their newest kept refresh token stays past the 8-hour sign-in and is checked every 240 s, so the issuer keeps confirming them. The sign-in again before a first passkey asks the refresh token the way an MCP consent does (Google `access_type=offline` with `prompt=login consent`). An `invalid_grant` clears the confirmation, ends every session and through it every MCP grant (ASVS 5.0 7.4.2), and the next passkey sign-in says "Je vereniging geeft je geen toegang meer". An MCP grant of a user with a passkey lasts while that passkey still signs them in. Users who came in by invitation, a role or the Congressus member list keep their passkey whatever the issuer says, and the penningmeester still ends anyone's access by hand.
- **How an account exists (owner, 2026-12-18 and 2026-12-19; #707, #995).** A sign-in at an issuer never creates an account by itself. An account comes from:
  - an invitation, accepted with a passkey or with the issuer, which links `iss` plus `sub`;
  - the Congressus member sync, while "Leden mogen inloggen en declaraties indienen" is on: a user without a role per member of the chosen statuses, linked on first sign-in by member id, which is the `sub`. Leaving the statuses sets `left_at` and ends access;
  - a proven domain's switch "Iedereen met een @domein-account mag declaraties indienen", off by default, for a generic issuer when it vouches for the address (`email_verified`, Google `hd`, Entra `xms_edov`).

  Linking is never by e-mail address (ASVS 5.0 6.8.1).
- **Invitations (#225, #354, #372).** The penningmeester and every bestuurslid invite with one role or none, never as penningmeester. The signed link `/invitations/<user>` works 24 hours and only the latest one per user. Limits: `INVITATION_LIMIT_PER_USER=20` an hour, `INVITATION_LIMIT_PER_VERENIGING=100` a day. Without an issuer a pasted list or CSV invites everyone without a role, refused whole if it does not fit the day (owner, 2026-12-20). A pending vereniging invites only bestuur roles.
- **Passkeys (#66).** `webauthn-rs` 0.6, discoverable, `userVerification: required`, ES384, ES256 and RS256. The user handle holds the vereniging id and the user id. Adding or removing one needs a fresh passkey sign-in (ASVS 5.0 7.5.1) and mails the user, and for a penningmeester the other penningmeesters and the bestuur (6.3.7). A new device gets a mail (#445).
- **Second factor for full-ledger roles (owner, 2026-12-15; #57).** The penningmeester, bestuur, kascommissie and aspirant-penningmeester need a passkey or security key; after a one-factor issuer sign-in they go to `/sign-in/second-factor`. An issuer `amr` of `mfa`, `hwk` or `swk` counts as more (RFC 8176). Synced passkeys count, a recorded deviation from ASVS 5.0 6.3.3 with these controls: UV always, backup flags stored and shown, the penningmeester may require keys without backup (#444), fresh sign-in for factor changes, device and failure mails, short sessions, everything audited.
- **Single-factor members (owner, 2026-12-15).** A member with one factor only submits and reads own declaraties; `User::role` gives no role. Recorded deviation from ASVS 5.0 6.3.3, mitigated by the "nieuw IBAN" warning, a mail per declaratie, `DECLARATIE_LIMIT_PER_USER` and the stored `amr`.
- **Roles (4.5).** One role per user per vereniging in `roles`; what each role reads and books is in 4.5. For sign-in, the four full-ledger roles above need the second factor, a user without a role signs in as a member, and a changed or revoked role ends that person's sessions (#414).
- **One account per vereniging (owner, 2026-12-15).** Someone in two verenigingen has two accounts. A switcher in the sidebar lists the accounts of the same address from `sign_in_accounts()` (owner, 2026-12-19; #812); switching to one not yet signed in asks its own passkey or issuer.
- **Recovery (owner, 2026-12-15; #442).** The first passkey gives 10 recovery codes of 120 bits, stored as SHA-256. `/recovery` takes the address and a code, then a 6-digit mail code (10 minutes, 5 attempts) before a new passkey; same answer for every address (#999). Without a code, the penningmeester resets another user's passkeys; a penningmeester's are proposed by one bestuurslid and confirmed by a second (owner, 2026-12-17; #443), expiring after 7 days. The team never resets.
- **Signup code (owner, 2026-12-16).** 6 digits, 15 minutes, once, bound to the session, 5 attempts (ASVS 5.0 6.6.2, 6.6.3). It confirms an address and logs no one in.
- **Fresh sign-in.** A change that asks a fresh sign-in takes a passkey, or for a user without one a new sign-in at the issuer (ASVS 5.0 7.5.1). The issuer's answer counts once, within 5 minutes of its `auth_time` (#1230, #1280).
- **Name and e-mail address (#1091, #1230).** A user changes the own name and e-mail address under Mijn account, Profiel; a member synced from Congressus changes both in Congressus only. A new address asks a fresh sign-in and waits encrypted in `users.pending_email` with `pending_email_at`, until a signed link of 24 hours to that address is confirmed with a click (ASVS 5.0 6.4.1); a later request voids the earlier link. Confirming moves `email`, `email_index` and `sign_in_index` together, refuses an address another account of the vereniging holds, and mails the old address (ASVS 5.0 6.3.7). A change of the vereniging's notice address mails the old one too.
- **Sessions (owner, 2026-12-16).** 30 minutes idle and 8 hours absolute for every tenant session, single-factor members included (#479); a new id at sign-in, "Overal uitloggen", `GET /session` for open tabs (#401). "Andere sessies beëindigen" asks a fresh sign-in first (ASVS 5.0 7.5.2; #1280) and also ends the user's MCP connections (4.15). Sign-in requests: `SIGN_IN_LIMIT_PER_SESSION=10` and `SIGN_IN_LIMIT_PER_ADDRESS=60` a minute (#161), behind `TRUSTED_PROXIES` (#283).
- **Admin sign-in (owner, 2026-12-17; #418).** Only the stichting's Google Workspace (`ADMIN_GOOGLE_HD`), through the same OIDC client (#862), with roles from `ADMIN_GROUP_BESTUUR` and `ADMIN_GROUP_SUPPORT`. Sessions end after 15 minutes idle and 2 hours absolute. The Workspace enforces a passkey second step, which OpenCash cannot see (#520).
- **Congressus API (owner, 2026-12-14).** An optional API key, stored encrypted by the penningmeester of an active vereniging (#55), runs the member sync, the `member` webhook (#856) and the sale invoice import (#697), all through one rate-limited gate per vereniging on the `congressus` queue (#1054). Each invoice is a proposal in Te verwerken (#58); direct debit and storno lines on the bank statement match invoices (#698). The detailed rules are on those issues and in `src/models/congressus_*.rs`.

### 4.5 Kostenplaatsen

A kostenplaats is a cost centre: a dimension on the journal line in the vereniging's one ledger, never a separate administration, so the jaarrekening stays one whole.

- **Number and Actief (owner, 2026-12-16).** Three digits, 100 to 999, unique per vereniging (a `CHECK` and a unique index); "Algemeen" is 100 at signup and is the one default kostenplaats, which triggers keep exactly one of and which can never be deactivated or deleted (#196, #199). The penningmeester renumbers; history follows the internal id. The name is encrypted (4.1) without a blind index; selects search number and name. An inactive kostenplaats leaves the booking selects and stays in every report; once a line uses it, foreign keys refuse its deletion. Every line on a result account carries a kostenplaats, default "Algemeen", except a declaratie, which never falls back to it; on a balance account it is optional.
- **Subkostenplaatsen (owner, 2026-12-16; `research/activiteiten.md`).** One level under any kostenplaats, a two-digit number unique within it ("210.01 Borrel november"), no budget, dates or status, off until the penningmeester enables the layer. Numbers are assigned automatically. A composite foreign key `(vereniging_id, kostenplaats_id, subkostenplaats_id)` keeps a sub under its line's kostenplaats. Whoever books creates them; a used one is only deactivated. Reports split per sub with a "Zonder subkostenplaats" row; the XAF export writes it to `trLine/project`. A deposit for an event in a later boekjaar goes to "Vooruitontvangen deelnemersbijdragen" (`BSchOpaNbi`).
- **"Is een commissie" and no access (owner, 2026-12-16).** The flag only groups the display; a kostenplaats grants no role, access or right.
- **Own kas or bank account (owner, 2026-12-15; #538, #540).** The penningmeester links `BLimKas` or `BLimBan` accounts of the vereniging to at most one kostenplaats each. Only the penningmeester adds, edits, renumbers, deactivates or deletes kostenplaatsen.
- **Budgets (owner, 2026-12-15, 2026-12-16; #127, #391, #859, #904).** Per kostenplaats per boekjaar budgeted income and costs, never per account, plus an "onvoorzien" line. A begroting version carries a name and the ALV date: without the date it is provisional and editable, with it the database refuses changes; a herbegroting starts as a copy of the adopted version. A named range of a hundred (300 Commissies) is a report heading. Reserve additions and withdrawals form their own block per version, from the resultaatbestemming (rules on #859), and get their own table in the Excel, CSV and PDF export. A budget never blocks: one threshold per vereniging (`budget_warning_percent`, default 80) gives "Bijna op" and "Over budget" wherever costs show, the approval dialog included (#508).
- **Roles (owner, 2026-12-14, 2026-12-15, 2026-12-16).** The penningmeester is responsible for everything financial; two bestuursleden appoint one, the database keeps at least one, and only the penningmeester changes or ends a role, which keeps its row with an end time. Every bestuurslid reads the whole ledger (BW 2:9 lid 2, 2:48 lid 1); the bestuur decides who else books. The voorzitter is a title (BW 2:37 lid 7). The kascommissie, appointed by the ALV with its date, reads everything during the appointment and changes nothing; a bestuurslid cannot hold it (BW 2:48 lid 2). The aspirant-penningmeester reads what the penningmeester reads and changes nothing. An advisory body gets no role (owner, 2026-12-19, #853). Roles come only from a person, never from an issuer or Congressus group (owner, 2026-12-19, #1056).
- **Declaraties (owner, 2026-12-14, 2026-12-15, 2026-12-16).** Every member submits; there is no setting for it. A submitter gives the receipt (photo or PDF, required), the date, the amount, a description and the IBAN with account holder, and sees only their own. The penningmeester sets account, kostenplaats, subkostenplaats, kind ("aankoop voor de vereniging" or "eigen kosten (reiskosten)", 6.1) and btw on approval, booked against Nog te betalen declaraties on the expense date (#35). It books only what the penningmeester chose: approval, in the app and over MCP, refuses a missing kostenplaats, a missing subkostenplaats while the kostenplaats has active ones, and missing btw for a btw-plichtige vereniging (owner, 2026-12-20; #1287, #1306). Nobody decides their own declaratie, which the database refuses. A deadline, default 60 days (`declaratie_deadline_days`), warns and takes a reason (#437). Congressus can prefill the IBAN with the `bank` scope, off by default (#476). Payout is a pain.001 file where a verified bank profile exists, otherwise by hand; the bank line closes the declaratie (#131, #660).
- **Declaratie privacy (owner, 2026-12-15).** Only the penningmeester, the aspirant-penningmeester and the kascommissie see the IBAN (BW 2:48 lid 2); it is encrypted. A receipt follows 4.11. A daily job removes the receipt, IBAN, name and blind index of a declaratie rejected 12 months ago; the decision and reason stay 7 years, and a legal hold stops the job (#506, #436, 4.14).

### 4.6 Rules as code

Fiscal rules from the Belastingdienst and other bodies are vendored under `docs/specs/` and turned into Rust (owner, 2026-12-14). A committed generator in `scripts/rules/` writes each `@generated` module under `src/rules/` (btw tariffs and rubrieken, herziening, vrijwilligersregeling) with the source files and their sha256, and every rule carries its citation and validity period. The sources per rule area are in [rules-as-code.md](rules-as-code.md); RJ 640 is not licensed and not cited.

### 4.7 BTW status

A vereniging is an ondernemer by what it does, not by registration (Wet OB 1968 art. 7), so it can owe btw without a number. VPB liability is separate (Wet Vpb 1969 art. 2 lid 8). Prior art is in `research/btw-onboarding.md`.

- **Decided (owner, 2026-12-14).** Signup asks one optional question, "Doet jullie vereniging btw-aangifte? Ja / Nee / Weet ik niet", that never blocks. Settings hold a status with a start date, never inside a period marked as filed; such a period takes no new line with a btw code.
- **Built (#256, #152, #305).** `btw_status` holds one row per start date: `btw_plichtig`, `kor` (art. 25a) or `niet_btw_plichtig`; no row means not liable. VPB, voorraad and boekverkoop are switches only the penningmeester changes. An account shows when its `show_when` holds (`account_shown`), and stays while it has a balance in an open boekjaar. The database refuses a start date in a filed period.
- **Numbers (owner, 2026-12-15, 2026-12-18; #568, #554).** The omzetbelastingnummer (9 digits passing the elfproef, B, a subnumber not 00; ODB element 621088) and the btw-id (NL, 9 digits, B, 2 digits) are optional and encrypted. OpenCash checks the btw-id at VIES `POST /check-vat-number` (`specs/vies/PROVENANCE.md`) within 10 seconds, keeps it whatever the answer, warns when VIES does not know it and shows "VIES is niet bereikbaar" on failure, never "ongeldig".
- **Filing period.** Month or quarter (Uitvoeringsregeling AWR 1994 art. 25), from the aangifteschema in 4.9; an annual return is never open to a vereniging.
- **Decided (owner, 2026-12-15).** Every purchase and declaratie line has a destination, taxed, exempt or mixed, default taxed (#81). A correction up to € 1.000 goes into the next return; above it OpenCash prepares a suppletie overview (#79). A vereniging without btw gets a warning on sponsoring, bar or ticket income above the thresholds. OpenCash makes no sales invoices with btw: Congressus does.
- **Mixed use (#82, decided 2026-12-17).** First the penningmeester splits off the non-economic part with a verdeelsleutel per boekjaar and its reason (besluit "Omzetbelasting, aftrek van omzetbelasting" §3.3.3); OpenCash computes, never chooses. Then the pro rata per period, rounded up to whole percents (UB OB 1968 art. 11, 12; §3.3.4.2), with a herziening in the last period (art. 12 lid 3). Each deductible amount rounds half up to the cent (own design). Under the KOR nothing is deductible (art. 25a lid 4). Upstream report #336.

### 4.8 Chart of accounts on RGS

**Decided (owner, 2026-12-14).** Every account carries an RGS code, and the jaarrekening and VPB reports run on that code, never on the number or name. OpenCash loads the full RGS schema (3.9 has no selection for verenigingen) into `rgs_codes`, with each code's short description (Omschrijving (verkort)), which the code pickers and the chart show; RGS states no reuse terms, and the owner decided on 2026-12-21 to ship the descriptions anyway (#1396).

- **Numbers.** A required decimal number per account, digits only stored as text, one length per vereniging (4, 5 or 6, default 4; a longer length pads with zeros), unique per vereniging. Postings reference the account, so renumbering is allowed with an audit record. A first digit that does not fit the RGS side warns. Rubriek 7 holds only inkoopwaarde; other costs go in 4 by nature with the kostenplaats as dimension.
- **Default chart (owner, 2026-12-15).** 86 accounts for student associations, 73 on and 13 one click away, in [research/default-chart-of-accounts.md](research/default-chart-of-accounts.md), checked by `scripts/rgs/check-default-chart.py`.
- **Editing (#528, #358).** Only the penningmeester enables, adds under a bookable code, renames, translates, renumbers and disables. Names are encrypted (4.1). The database refuses deleting a used account, moving it between `B` and `W`, disabling it with a balance in an open boekjaar, and changing a closed year's code (`boekjaar_accounts`). An imported chart keeps its numbers; OpenCash proposes codes and maps per-commissie accounts to nature plus kostenplaats, each confirmed.
- **Reserves (owner, 2026-12-15, 2026-12-16; #126).** A reservation is a bestemmingsreserve in equity (BW 2:373 lid 1), shown as resultaatbestemming. Default on 0510 and 0520 (`BEivBerBer`); one click 0530 and 0540. The Reserves page shows purpose, decision and movements per year. A buffer floor in euros warns on the balance; a floor in months of costs is open.
- **Lines.** The btw rubriek comes from a btw code per line; the VPB onderneming split is a per-account default per line; foreign currency is booked in euros with rate and source.
- **RGS versions (#515, #524; owner, 2026-12-18).** A boekjaar keeps the version it opened with. `scripts/rgs/generate-mapping.py` writes `database/rgs/mapping-<old>-<new>.csv` into `rgs_mappings`. A move to the next version is proposed, confirmed by the penningmeester (`rgs_moves`) and applied when the next boekjaar opens; a split or missing mapping is never guessed.

### 4.9 Boekjaar and bestuurswissel

- **Boekjaar (owner, 2026-12-14, 2026-12-15).** The statuten set it, otherwise the calendar year (BW 2:10a). Signup asks the start date with no default (37 of 39 known boekjaren differ from the calendar year). It lasts twelve months; only a first year or a statuten change differs. The first may start on the founding day; every later one starts on the first of a month and ends on the last day of one, because btw periods are whole months (#276). A half-year bestuur does not change it.
- **Btw periods (#146, #234).** An aangifteschema per vereniging: rows with a start date, month or quarter, and the opening month of a quarter (Uitvoeringsregeling AWR 1994 art. 25 lid 1 to 3). A period runs over the boekjaar boundary.
- **Bestuurswissel (owner, 2026-12-19, #853, #1009).** No record of its own: it is "Overdragen aan een nieuwe persoon" plus role changes, each audited. Overdragen renames the account, removes passkeys, recovery codes, sessions and the issuer link, and invites the same address (ASVS 5.0 6.4.6). A penningmeester account needs a second bestuurslid; own accounts need a fresh sign-in (`prompt=login`, `max_age=0`, #902). Below two people with penningmeester or bestuur, a warning, never a block.
- **What is still open (owner, 2026-12-19 and 2026-12-21; #1378).** One server function, `OpenItem::of`, lists what is open: bank lines in Te verwerken with the due recurring bookings, declaraties to review and to pay, unlinked documents, the user's own concepten, the open posten of today with their totals, per bank account the last statement date with a difference or a gap, and every boekjaar that ended and is still open with its jaarstukken due date. Each line shows only when its list opens for the reader, so it always links somewhere the reader may go. Overzicht shows it as "Te doen" to the penningmeester, the bestuur and the aspirant-penningmeester, also while the boekjaar has no entries yet (#1413); the documents line counts exactly the documents Documenten lists under "Nog te koppelen"; the "Account overdragen" dialog shows it to the outgoing person, and the handover dialogs in Gebruikers en rollen show it without concepten, which are private to their author. No checklist, no btw-tijdvak line, no "from your predecessor" label, and nothing blocks the handover; concepten stay with the handed-over account.
- **Jaarstukken (owner, 2026-12-15).** OpenCash reminds of the six-month term (BW 2:48 lid 1), prints balance, staat van baten en lasten and a figures-only toelichting (#961) to sign on paper, and writes no jaarverslag.

### 4.10 Documents

**Decided (owner, 2026-12-14).** One archive per vereniging for receipts, invoices, declaraties and statements, searchable by date, amount, tegenpartij, kostenplaats, boekjaar and status. A linked document cannot be removed before its retention date (4.11); a trigger allows one link and refuses unlinking. Text recognition runs only on own servers.

- **Storage (owner, 2026-12-20).** A `documents` row with an encrypted file name; its one file is AES-256-GCM encrypted under the vereniging's key and stored on the app server's disk (`FILESYSTEM_DISK=local`) as `documents/<vereniging>/<id>/original` (`tests/it/documents.rs`). Hetzner Object Storage is planned, #1167.
- **Limits (#559, #652).** PDF, JPEG, PNG, WebP, HEIC, and UBL in Documenten, typed by content; 10 MB per file, 5 per upload. Two uploads are read at a time; a wait over 10 seconds answers "Het is nu druk met uploaden" with `Retry-After`. Uploads are read before the request takes a database connection (#580, #634).
- **Legible copies (owner, 2026-12-15; #1166; `research/document-storage.md`).** A photo is re-encoded as JPEG without EXIF to at most 400 KB, which BW 2:10 lid 4 and AWR art. 52 lid 5 allow. A PDF or e-invoice is kept byte for byte.
- **PDF pages drawn on view (owner, 2026-12-20; #1210).** The browser never opens an uploaded PDF itself. `hayro` draws a page as JPEG only when someone views it, within the upload's limits (10 seconds per page, ASVS 5.0 15.2.2; the same two reading slots), and keeps it only in that request's memory (`no-store`, never on disk). The upload draws the first 20 pages once to check the time and discards them. The Te verwerken and Documenten lists show a file-type icon, name, date and amount, no preview. Stored page images took 148.0 of 382.4 MB of a busy year against 2.3 MB for the PDFs (`research/document-storage.md`).
- **Scanning (#1052; ASVS 5.0 5.4.3).** Every stored upload passes ClamAV after the type check and before reading, over `INSTREAM` on the local `clamd` socket. A hit, a timeout over 30 seconds or no answer refuses the upload; the log holds only the verdict (`../deploy/hetzner/README.md`).
- **Linking (#344).** A document in "Nog te koppelen" may carry amount, date and tegenpartij; OpenCash proposes the matching Te verwerken line, and linking books both in one transaction.

### 4.11 Retention, leaving and export

The bewaarplicht (BW 2:10 lid 3, AWR art. 52 lid 4; Wet OB 1968 art. 34a) rests on the vereniging. OpenCash, as processor, deletes at the end (AVG art. 28 lid 3 onder g), keeps its own schedule and keeps nothing for a vereniging that leaves (owner, 2026-12-15).

- **Retention (#759, #602; owner, 2026-12-18).** Each boekjaar is kept 7 years after its end plus 1 export year, shown on every page until it goes (#761). A daily job sends the penningmeester, every bestuurslid and the general e-mail address one notice 3 months ahead, without the vereniging's name (#608), worded "op of na `<datum>`" so it stays true under a hold. An owner function then deletes the boekjaar's data in one transaction; its saldi stay in the append-only `carried_saldi`, so later reports keep their figures (BW 2:10 lid 1). The closed XAF year of a switch-over goes on its own date (#594). No setting keeps data longer for a naheffing.
- **Current documents stay longer (#643).** The date is the latest of boekjaar end plus 7, the close of the linked item ("Actueel tot", or the fixed asset) plus 7, and first use plus 9 for onroerende zaken, then the export year. Such entries wait in `kept_entries`.
- **Leaving (Data Act art. 25; #759, #760).** One bestuurslid sets the end date under Instellingen, Export en opzeggen and ticks that the vereniging keeps its own administration; the bestuur and the general e-mail address get a mail. Then 30 days read-only with download (writes get 403, an MCP write tool a tool error, and a trigger refuses a new entry, declaratie, document or MCP write in the database, as for a suspended vereniging; #1321), then `vereniging:delete-departed` deletes everything unless a hold or a running bezwaar (4.3) blocks it: the key first, at most three `key_deleted` records per 24 hours. The confirmation says the backups expire within 35 days. Mechanics and residual risk: [operations/openbao.md](operations/openbao.md). From the read-only day no job fetches from Mollie or Congressus (#809). Any bestuurslid withdraws the vereniging's own notice until the last read-only day, and it is active again at once: writes, the trigger and the jobs follow `leaves_on` (owner, 2026-12-21; #1390). The withdrawal mails the bestuur and the general e-mail address, naming who withdrew and that the vereniging stays active (owner, 2026-12-21; #1416). A rejected, suspended or liquidated vereniging withdraws nothing. The withdrawal locks the vereniging's row, as `start_exit_deletion` does, and reads the date after the lock; the trigger `notice_stands` refuses it once a `key_deleted` record exists, so a withdrawal and the deletion never both succeed.
- **Liquidation.** Everything works during the vereffening (BW 2:19 lid 5). The team records its end with `vereniging:liquidated <id> <datum>`; 90 days for the vereffenaar (BW 2:24) count from the later of that date and the recording day (#809).
- **Dormancy (#759, #642).** After 24 months without a role holder's sign-in (`role_signed_in_on`), one notice goes, the Mollie and Ponto connections end and the Congressus sync stops until a role holder signs in. Nothing turns read-only or is deleted early.
- **Hold (owner, 2026-12-15).** The stichting's bestuur records a preservation order as a hold on the admin chain; nothing is deleted while it runs (4.14).
- **Nothing remains after deletion,** not even totals (AVG art. 4 punt 1). An early-deletion request is suspended with a pointer to leaving (EDPB 07/2020 para. 149); a detail that must go is redacted while the entry stays (#744, `redactions`).
- **Export (#102, #107; owner, 2026-12-15).** One ZIP per boekjaar, streamed and stored nowhere: CSV tables, report PDFs, documents, bank files, XAF 4.0 (`crates/opencash-xaf`, checked against the vendored XSD on write and read; none for a boekjaar spanning three calendar years; OpenCash writes the `RGScode` on every account even where rule [0003] asks a unique one, because the default chart gives some codes to more than one account) and `MANIFEST.sha256`. It is complete, IBANs included, as the vereniging's only copy after leaving. Bestuursleden and the aspirant-penningmeester export (owner, 2026-12-18), audited. Files: [legal/export-formats.md](legal/export-formats.md).
- **Backups (owner, 2026-12-14, 2026-12-17, 2026-12-19).** Per part, never a whole-server copy or the unseal key; only the newest set on the app server in FSN1, the only off-host copy 35 days in an NBG1 bucket without Object Lock (#367), where each stored file goes up once and stays while a set lists it (#1259); a monthly restore test (#120). Mechanics: [deploy/hetzner/README.md](../deploy/hetzner/README.md).

```mermaid
stateDiagram-v2
  accTitle: Leaving OpenCash
    [*] --> Active
    Active --> Leaving: a bestuurslid sets leaves_on
    Leaving --> Active: a bestuurslid withdraws
    Leaving --> ReadOnly: day after leaves_on
    ReadOnly --> Active: a bestuurslid withdraws its own notice<br/>within the 30 days
    Active --> ReadOnly: vereniging liquidated
    ReadOnly --> Held: hold or bezwaar
    Held --> ReadOnly: lifted
    ReadOnly --> Deleted: after 30 days, 90 after liquidation<br/>key first, at most 3 a day
    Deleted --> [*]
```

### 4.12 Booking, closing and year end

- **Journal entries (#123).** The domain type and a deferred constraint trigger refuse an unbalanced entry; an entry states its line count. Posted entries never change. The database finds the boekjaar by date, refuses a date outside an open boekjaar and numbers per boekjaar without gaps. A result line without kostenplaats gets Algemeen. The forms are "Geld uit", "Geld in", "Overboeking" and "Memoriaal" (#269); the typed invoice btw wins over the computed rate, a difference over one cent needing a reason (owner, 2026-12-17, #330). RGS mutation codes are checked (#263).
- **Concepts** are private to their author, unnumbered and free to change until "Boeken" (owner, 2026-12-16). **Kopiëren and Herhalen** (owner, 2026-12-18, #604): a recurring entry appears in Te verwerken on each date; OpenCash never books it itself.
- **Corrections** are new entries. "Corrigeren" (#271) books the reversal and the corrected entry in one transaction with one reason; an entry is corrected once.
- **Proposals and automatic booking.** Bank lines are always proposals in Te verwerken. A Mollie settlement is one proposal to confirm; fully automatic is a setting, off by default, fed only by the scheduled fetch (5.1). Congressus invoices stay proposals until Congressus documents a final status. An automatic entry records "OpenCash automatisch", the rule and who enabled it (AWR art. 52 lid 6).
- **Two locks, no month close.** A btw-tijdvak marked as aangegeven refuses new lines with a btw-code in it (#152, 4.7). A boekjaar is `open`, `afgesloten` or `vastgesteld`; the penningmeester reopens an afgesloten one with a reason and the bestuur is told; after the ALV adopts it, it is final.
- **Year end.** The checklist only warns (kasopname, voorraad, open debiteuren, overlopende posten, afschrijvingen); closing with open points asks a reason, stored in `boekjaar_closing_reasons` with audit action `year_end_points_accepted` (#926). The kasopname (#1057) books a difference on 4620 Kasverschillen with a reason. Fixed assets (owner, 2026-12-16; #87) depreciate linearly per month, one proposed entry per year (BW 2:386 lid 4); a Geld uit or Te verwerken line on an asset account makes its asset in the same transaction, a roerende zaak with restwaarde 0 on the line's kostenplaats, and a line without one waits under Nog geen activum; the activeringsgrens is asked at signup, may stay empty and has no default, and only drives hints, never a refusal (owner, 2026-12-20; #1302, #1308); Herziening btw and the proposed pro rata follow UB OB 1968 art. 11 to 13a (owner, 2026-12-18). Comparative figures show the prior year (#88; BW 2:363 lid 5). The btw overview counts per period a line on 1600 or 1610 (`BSchBepBtw`, `BSchBepBoo`) as btw and any other line as turnover, per rubriek from `btw_codes` (#126). The audit chain is in 4.2.
- **Relaties (#973; owner, 2026-12-19).** `relaties` holds members, suppliers, sponsors and others; a line names a `relatie_id` only on an open-item account (`BVorDeb`, `BVorOvrLek`, `BSchCre`, `BSchOvsLed`), and Openstaande posten reports the balance per relatie (#963), with no matching of payments to invoices. The Relaties list shows Actief by default, so an inactive relatie with an open item shows only with Inactief picked, and Openstaande posten still lists it; the row of lines without a relatie shows only on the last page without search or Soort, with Actief in Status. Search decrypts names and member numbers; an IBAN or e-mail address matches exactly through its blind index. A relatie's running saldo counts every boekjaar, also when one boekjaar is shown (#1296). Declaraties, bank lines, Congressus invoices and their Mollie payments fill it in (#1028, #1029, #1170, #1171).
- **Beginbalans (owner, 2026-12-16, #224).** One opening entry on the first day of the first boekjaar, balance accounts only, each line with mutation code `Beg`; its correction keeps `Beg` (#346).
- **Overstap met XAF (#107, #550, #599; owner, 2026-12-18).** While the first boekjaar is open and empty, the penningmeester reads in the current year from the old package up to the switch-over date, the last closed year, or both, as XAF 4.0 or 3.2 (#1178, #1180), checked against the XSD or the 3.2 specification and FunHie rules. A year the package split into a first file and continuation files (`Vervolgbestand x van y`, Toelichting 4.0 section 1.4) is picked as one group and joined in number order; a missing or doubled number is refused (#1182). The penningmeester maps accounts, kostenplaatsen and btw-codes and confirms before anything is booked. Lines before the switch-over date become immutable history lines that every report reads; earlier btw-tijdvakken count as filed elsewhere. Only relaties with an open saldo come along (#1181; owner, 2026-12-20). A manual booking proposes per account the relatie of the last line that names one: a booking in OpenCash first, then the XAF history in file order, then the beginbalans (#1253). Reading in, discarding and confirming are audited; every role downloads the confirmed files, and the full export carries them in `vorig-pakket/` (#598). The step leads Aan de slag (#1177, #1179).
- **Overstap vanuit Excel or e-Boekhouden.nl (owner and orchestrator, 2026-12-21, #1376).** OpenCash reads no bookings from a spreadsheet: a vereniging that kept its books in Excel starts on the first day of a boekjaar and enters the beginbalans by hand (manual "Overstappen vanuit Excel"). e-Boekhouden.nl exports an auditfile in "Versie 2.0" or "Versie 3.2", laid out per week or per month; the 3.2 file reads in through the XAF switch above in either layout; OpenCash does not read 2.0.

### 4.13 Verwerkersovereenkomst and privacy

Stichting OpenHospi is processor for the bookkeeping, user accounts, invitations and mail to users, and controller for signups, security logs, error reports and mail about signups and help (AVG art. 4 punt 7 and 8; #606).

- **Texts.** [legal/verwerkersovereenkomst.md](legal/verwerkersovereenkomst.md) is an own Dutch text modelled on Decision (EU) 2021/915, version 1.0 adopted by the stichting's bestuur on 2026-12-19 with [legal/gebruiksvoorwaarden.md](legal/gebruiksvoorwaarden.md); no lawyer read them (#114, #118, #742). Only verenigingen established in the Netherlands.
- **Sub-processors (owner, 2026-12-15):** Hetzner, Google Workspace (mail over its SMTP relay, no EU data region, accepted; #109) and Sentry (no tenant personal data, AI features off). All accounts are in the stichting's name. Mollie is its own controller, Congressus the vereniging's processor. The comparison of Google's and Sentry's terms (AVG art. 28 lid 4) is in `docs/specs/processor-terms/PROVENANCE.md` and #742.
- **Owner choices (2026-12-18, #742):** no liability cap; a new version applies 30 days after the mail, with a free exit; restrict to reading and exporting on misuse (#745); files clearly outside the administration removed after contact (owner, 2026-12-20); no named court.
- **Acceptance:** one bestuurslid at signup with an authority declaration (BW 2:45, 3:61 lid 2), recorded in `agreement_acceptances` (#555, #759).
- **Mail (owner, 2026-12-15; #661).** Through Google Workspace's SMTP relay, as an own `lettre` transport on the framework's extension point (laravel-rust 0.4 `mail.md`, "Writing a transport") over the process's aws-lc-rs provider: IPv4 relay addresses only, port 587 with required STARTTLS (RFC 3207), no login, 60 seconds per message. A message without its own `Reply-To` gets `MAIL_REPLY_TO_ADDRESS` (support@opencash.nl). Each mail says which vereniging and what happened.
- **Team notices (#743)** go from the admin to every bestuur in its own language without the admin seeing the bestuur's addresses; only the applicant's contact of a signup is shown to the team (4.3). Breaches follow [legal/procedure-datalekken.md](legal/procedure-datalekken.md) (#747).
- **Other texts:** [legal/geheimhoudingsverklaring.md](legal/geheimhoudingsverklaring.md); the registers ([legal/register-verantwoordelijke.md](legal/register-verantwoordelijke.md), [legal/register-verwerker.md](legal/register-verwerker.md); #110), internal; the [privacy statement](legal/privacyverklaring.md) with the [belangenafweging](legal/belangenafweging.md) (#115); the models for verenigingen (`legal/model-*.md`, #116).
- **No special build for AVG art. 9** (owner, 2026-12-18; #606, #609, #667) and no DPO (AVG art. 37; #603).

### 4.14 Demands from justice

The stichting's bestuur handles every demand with [legal/procedure-vorderingen.md](legal/procedure-vorderingen.md) (#117; owner, 2026-12-15).

- Check form, legal basis, authorisation and scope first; give only what is compelled; decrypt only under a written order that names its basis.
- Bookkeeping data needs a rechter-commissaris (Sv 126ng); a user's name and e-mail address do not (Sv 126n, 126na).
- The vereniging is not told of a Dutch demand under Sv 126n, 126na or 126nc to 126ni (Sv 126bb lid 5); it is told of a European order unless the authority objects (Regulation (EU) 2023/1543 art. 5 lid 7), and otherwise before processing. An AWR art. 48 demand is told to the vereniging first, which hands over the export.
- A preservation order becomes a hold (4.11). The software builds nothing else for demands.

### 4.15 MCP server

OpenCash offers an MCP server at `https://app.opencash.nl/mcp` through which Claude or another client does nearly all bookkeeping the user may do, over OAuth 2.1 with OpenCash as its own authorization server, never an API key (owner, 2026-12-20; #1135). The design, sources and threat model are in [research/mcp-server.md](research/mcp-server.md). Built: the authorization server (#1136), the switch and the connection lists (#1137), `/mcp` (#1138), the read tools (#1139, #1250) and the write tools (#1140; #1269, #1279, #1307). The read tools, under scope `boekhouding:lezen`, list the boekjaren, the chart of accounts, the boekingen with search and pages, one boeking with its lines and document metadata, the relaties, the kostenplaatsen with their begroting, Te verwerken with the proposed booking, the reports and the declaraties. The write tools, under scope `boekhouding:schrijven`, save a concept, post and correct a boeking, add a subkostenplaats, upload and link a document, add and change a relatie, book every kind of Te verwerken item (bank lines, duplicates, foreign-currency lines, bank changes, Congressus invoices and collections, Mollie days, settlements, invoices and movements), and approve or reject a declaratie. Scope `declaraties` submits and lists the user's own declaraties. Each write runs once per idempotency key of its grant, in one transaction with the key, so a retry returns the stored result; a write that brings a kostenplaats to its warning threshold or over its begroting is refused until the call confirms it with a reason, as the booking form warns (4.5). Each tool is guarded by the policy of the app page for the same data; a refusal or a foreign id is a tool error. A write tool takes the page's own form type as its input, so the app and the client share one validation, and a description the page takes from the session language takes the user's stored language (#1307). The statement upload stays in the app. `/mcp` runs on the official Rust SDK `rmcp` 3.16.0, so OpenCash keeps no protocol code of its own (owner, 2026-12-20): the framework route hands the request to `rmcp`'s stateless Streamable HTTP service, one JSON answer per request (MCP `basic/index.mdx`, "Statelessness"), and the tools live in `src/mcp/tools/`, one module per area of the app. `rmcp` runs each request in its own Tokio task without the framework's context, so a tool hands its work back to the request's task, which runs it in the vereniging's scope (laravel-rust `context.md`, "Spawned tasks"). Only revision 2026-07-28: a missing or other `MCP-Protocol-Version` gets `400`, a foreign `Origin` or `Host` `403`. Limits per minute: 600 per client address and 120 per connection (`MCP_LIMIT_PER_ADDRESS`, `MCP_LIMIT_PER_GRANT`). A tool outside the token's scopes answers `403 insufficient_scope`; a tool the role refuses returns a tool error (`isError`) the model can tell the user.

The consent page names the client's host first and larger, then the name its metadata document gives. A session signed in more than 10 minutes ago signs in afresh before a code is issued: with a passkey, or at the vereniging's issuer for a user without one (ASVS 5.0 7.5.3, #1318); a Google user without a kept refresh token signs in again at Google whenever they signed in (#1361). Redirect URIs are https or plain http to the loopback interface only (MCP 2026-07-28 `security-considerations.mdx`, "Communication Security"). `GET` and `POST /oauth/authorize` take 20 requests a minute per user together, since each fetches the client's metadata document when it is not cached (#1349), and a user uploads at most 200 documents an hour on the web and over MCP together (`DOCUMENT_UPLOAD_LIMIT_PER_USER`; ASVS 5.0 2.4.1).

**Decided (owner, 2026-12-20).**

1. A client books directly within the user's booking right; the entry and audit log show `via <client>`.
2. Every role may connect, each within its own rights; a token never exceeds the role at the time of the call.
3. Only the penningmeester switches the "MCP-koppeling", per vereniging, off by default; the bestuur gets a mail on each change. Off revokes everything.
4. The penningmeester sees and revokes every user's connections.
5. Refresh tokens: 14 days idle, 90 days absolute.
6. A client may approve or reject declaraties for the penningmeester, never its own; never payment files.
7. ASVS 5.0 Level 2 for DPoP and PAR, a recorded deviation; 60-second codes, 10-minute access tokens, `iss` and exact redirects stay.
8. A new connection sends no mail.

- **The issuer vouches for an issuer-only user (#1348, #1357, #1361).** For a user linked to the vereniging's issuer who has no passkey, a refresh answers `invalid_grant` and ends the grant once 8 hours passed since the grant was approved and no kept refresh token was confirmed by the issuer within the last 8 hours (4.4; ASVS 5.0 7.4.2). The consent takes a sign-in from the last 10 minutes, or else a sign-in again at the issuer that the consent itself asked; a re-authentication for another change does not count. A Google user without a kept refresh token confirmed within 8 hours always signs in again at Google for the consent, however recent the sign-in, because only that sign-in sends `access_type=offline` and keeps the refresh token; so a Google user's grant outlasts the 8 hours while Google still admits them. The 8 hours count from the approval, up to 10 minutes after the sign-in the consent rests on. Counting from the sign-in would store its time with every grant, a new column, to close a gap the 10-minute consent window already bounds. A user with a passkey keeps the grant its 90 days while the passkey signs them in, which for a member a proven domain let in depends on the issuer (4.4; #1350).
- **Reducing access is never refused (#1231).** In a vereniging that only reads (after its end date, or suspended) the penningmeester still switches the MCP-koppeling off and every user still revokes their own connections; switching it on is refused there. "Andere sessies beëindigen" ends the user's connections too, through a trigger on `users.sessions_ended_at`.
- **Connection lists (#1231).** The aspirant-penningmeester sees every connection of the vereniging, read only, without Intrekken. The lists name the scopes in neutral words.

Never through MCP: closing a boekjaar, roles, invitations, settings, integrations, leaving, the full export, the admin.

## 5. Integrations

Every integration lives on Instellingen, Koppelingen, a catalogue with one card per integration grouped by kind, showing Gekoppeld, Niet gekoppeld or Actie nodig (#909; owner, 2026-12-19). Each card has one Koppelen button: Mollie, Ponto and Recommand (Facturen, 5.3) redirect to the provider's consent, Congressus opens a dialog for the API key, and MCP is a switch on its page (4.15). Each integration has its own page, `/settings/koppelingen/<naam>`, with status, settings and Ontkoppelen. One list in `src/integrations.rs` drives the cards, their order, kind, way of connecting and page; a test fails when an integration has no page. Every role that reads the ledger sees the catalogue; only the penningmeester of an approved vereniging connects. No provider logos.

- **Congressus** serves three things only: sign-in, members and invoices (owner, 2026-12-19, #1056). It holds the SEPA mandates and makes the direct-debit file the vereniging uploads to its bank; OpenCash never makes one and matches the batch and storno's on the bank statement to the Congressus invoices. With an optional API key OpenCash also reads the sale invoices with btw per rate and their payments (4.4); an invoice stays a proposal until Congressus documents a final status (4.12). OpenCash reads `GET /v30/bank` only as a hint and writes nothing back (owner, 2026-12-15). Calls go through one paced gate per vereniging in its own night slot from 01:00 to 06:00 (#1054).
- **KvK lookup:** see 4.3.
- **Bank statements by upload** come first (owner, 2026-12-14): camt.053 for every bank that publishes a description, a reader per bank in Rust, never built against sample exports, so no CSV (owner, 2026-12-15). In scope: ABN AMRO, ING, Rabobank, de Volksbank (ASN, SNS, RegioBank) and Triodos. bunq (MT940) and Qonto publish no description and are on hold (owner, 2026-12-20, #41, #48). Only accounts in the vereniging's name: the penningmeester declares it, each statement is checked against the registered IBANs, and a statement without an IBAN or with one unknown account refuses the whole file. Only the penningmeester imports; lines wait in Te verwerken (6).
- **Line keys (#21, #564):** a line is stored once per account under the bank's reference, else a derived key over account, dates, amount, counterparty and description (`AddtlNtryInf`, `AddtlTxInf`), plus a sequence number among equal lines; message and statement ids never count, because de Volksbank renumbers them per download. `line_key_version` 2 replaces version 1; an ambiguous version 1 match lands in Te verwerken as a possible duplicate (Is dubbel or Beide houden, each audited; owner, 2026-12-18).
- **Reader (`crates/opencash-bank`, #22):** checks every element it reads against the version's XSD (`scripts/checks/iso20022-fixtures.sh`). De Volksbank's `<RvslInd>YES</RvslInd>` reads as `true` on its accounts only (#38, report #544). Triodos lines take the derived key (#40). Transaction codes show as the ISO 20022 family with an own label (#42).
- **Upload limits (#37, #1202):** one camt.053 or a ZIP of them, 10 MB (`MAX_UPLOAD_BYTES`), at most 1,000 files, 16 MB per file, 32 MB unpacked; encrypted, nested, symlinked, path-escaping or non-`.xml` entries refuse the whole ZIP (ASVS 5.0 5.2.2, 5.2.3, 5.2.5, 5.3.3). The upload is kept as it came.

### 5.1 Mollie and the Mollie-saldo

Mollie holds a member's payment on the vereniging's Mollie-saldo and transfers the net amount to the bank on the vereniging's own schedule (Mollie Balances, `transferFrequency`). Until then the vereniging has a claim on Mollie.

- **Connect (#61):** Mollie Connect OAuth with `state` (RFC 6749 10.12), the scopes in `src/mollie.rs`, client `MOLLIE_CLIENT_ID`/`MOLLIE_CLIENT_SECRET`, redirect `/integrations/mollie/callback`. Only the refresh token and the organisation's name and id are kept, encrypted per vereniging. Unlinking or leaving revokes the token (`DELETE /oauth2/tokens`) after removing the webhook (#831). Outside production every call uses test mode.
- **The scheduled pull is the source (owner, 2026-12-18):** every 15 minutes OpenCash reads the primary balance's new transactions, each payment and its payment link, into `mollie_transactions` (unique per Mollie id). A webhook on `/api/webhooks/mollie/{connection}` (`payment.paid`, `balance-transaction.created`, valid `X-Mollie-Signature` only, else `401`) only starts the pull early, at most once a quarter hour; a refused subscription is retried from the Mollie page (#966).
- **The Mollie-saldo is a tussenrekening under the vorderingen** on RGS `BVorTusTon`, reported on `BSchTusTon` when negative (owner, 2026-12-15): Mollie is an e-money institution, not a bank (BW 2:372 lid 1, Wft 3:29c lid 2). A Mollie Business Account with its own IBAN is a bank account (`BLimBan`). The Mollie card shows Mollie's balance next to the ledger's; at closing a difference with the balance report asks a reason, kept encrypted in `boekjaar_closing_reasons` (#832).
- **Start date and opening balance (#705, #934):** connecting sets the start to the first day of the current boekjaar, or the switch date if later, shown as `Ingelezen vanaf <datum>` with Wijzigen until something is booked. Only the difference with the balance report is booked once, as a memoriaal.
- **Gross booking:** revenue at the full amount with btw by the line's btw code (Wet OB 1968 art. 8); Mollie's costs per settlement (#769, default 4610 Mollie-kosten); deductible btw from Mollie's monthly invoice on its date (art. 15 lid 1 a, #782). Sums are rounded once per settlement period, half away from zero.
- **One proposal per day (#706; owner, 2026-12-18):** payments, refunds and chargebacks of a day wait in Te verwerken with codings from "Onthouden" or the last booking with the same key; a refund takes its payment's coding with the btw correction on its own day (art. 29 lid 1). Other balance transaction kinds wait for the penningmeester.
- **Congressus profile (#770; owner, 2026-12-20, #1171):** payments through the profile the penningmeester names book Mollie-saldo to Debiteuren (`BVorDebHad`), never to revenue. While a profile is named, the last Debiteuren account cannot be disabled; naming one enables the lowest-numbered Debiteuren account again with an audit record, and is refused without one (#1221). One payment books once, on Mollie's payment id.
- **Automatisch boeken (#833; owner, 2026-12-15, 2026-12-19):** off by default, switched by the penningmeester; books complete past days, settlements and invoices as "OpenCash automatisch" in that person's name, and stops with `Automatisch boeken staat stil: <naam> is geen penningmeester meer` when they lose the role.

```mermaid
sequenceDiagram
  accTitle: A Mollie payment from payment to the bank
    autonumber
    actor L as Member
    participant C as Congressus
    participant M as Mollie
    participant B as Bank
    participant O as OpenCash
    C->>O: Sale invoice, ticket € 10.00
    Note over O: Debiteuren 10.00<br/>to Omzet evenementen 10.00<br/>(no btw here, a taxed sale splits by btw code)
    L->>M: Pays € 10.00 with iDEAL
    M-->>O: Webhook payment.paid (a signal only)
    O->>M: Pull payments and balance transactions<br/>(on schedule, or early after the signal)
    Note over O: Mollie-saldo 10.00<br/>to Debiteuren 10.00
    M->>M: Settlement: revenue minus costs
    O->>M: Fetch the settlement at the transfer
    Note over O: Mollie-kosten 0.35 (btw included)<br/>to Mollie-saldo 0.35
    M-->>O: Monthly invoice with btw
    Note over O: Te vorderen btw 0.06<br/>to Mollie-kosten 0.06<br/>(on the invoice date)
    M->>B: Transfer € 9.65
    B->>O: Bank statement, line in "Te verwerken"
    Note over O: Bank 9.65<br/>to Mollie-saldo 9.65
    Note over O: Mollie-saldo is 0.00 again<br/>and equals the balance at Mollie
```

### 5.2 Bank accounts through Ponto Connect

The PSD2 link runs through Ponto Connect (Isabel NV, #181). The vereniging contracts with and pays Ponto itself; OpenCash names no price (owner, 2026-12-16). The research is in [research/ponto-integration.md](research/ponto-integration.md); the upload stays the path that always works.

- **Connect:** only the penningmeester of an approved vereniging. OAuth with PKCE S256 and `state`, scopes `ai name offline_access`, every call over mTLS with OpenCash's client certificate; a missing setting with `PONTO_CLIENT_ID` set stops the server. `ponto_connections` keeps the refresh token encrypted; `ponto_accounts` links only euro accounts with an IBAN (a database check). A new euro account registers itself as a bank account (owner, 2026-12-19, #982).
- **Read (owner, 2026-12-19):** a queued job at 03:00, 09:00, 15:00 and 21:00, an hour after Ponto's own syncs; "Nu verversen" asks a sync with the penningmeester present. A signed webhook on `/api/webhooks/ponto` (RS512 JWT, `jti` replay check) only queues a read.
- **Booked transactions only, no balances:** each line is stored once as `ponto:1:<transactie-id>`. A bank correction updates a waiting line; a booked line keeps its values and Te verwerken shows old and new until Gezien (#1036, #1105). Lines in another currency go to `bank_foreign_lines` and are never summed (#1124).
- **One source per account and date:** from the start date Ponto reads; an upload only fills history before it.
- **Consent:** a notice 14 days before the bank's consent ends, one e-mail at 7 days; the last read's outcome shows on every bank page (#1037).
- **Unlinking** ends the integration at Ponto. The link is outside the post-quantum rule (4.2).

### 5.3 Receiving e-invoices over Peppol

**Decided (owner, 2026-12-20; #1155).** A vereniging receives e-invoices through its own Peppol service provider from the NPa list, which it contracts and pays; the provider is the vereniging's processor. OpenCash runs no Access Point and no PKI. Only a vereniging with a KvK number (0106) or btw-nummer (9944) links (NL PASR §1); others upload. Outside the post-quantum rule. Sending is not planned: Congressus makes the sales invoices. Provider choice: [research/peppol-providers.md](research/peppol-providers.md).

- **Recommand (built, `src/recommand.rs`).** OpenCash is a public client without a secret: its client id is the address of its own metadata document (`/api/oauth/recommand/client.json`). The penningmeester grants one team; a grant for more teams or fewer rights is refused and revoked at once. `state` and `iss` are checked (RFC 9207). The refresh token is stored encrypted and replaced before every fetch, because Recommand treats a reused token as theft; `invalid_grant` shows "Actie nodig". The Recommand account belongs on the vereniging's general e-mail address, so a bestuurswissel changes nothing (owner, 2026-12-20).
- **Fetch.** Daily at 05:30 and after a signed webhook, OpenCash reads the inbox with the raw XML per invoice or credit note. Each document gets one row under Recommand's document id (unique per vereniging) with its outcome: stored, duplicate, refused by the UBL reader of #28 (4.10) with the reason, or skipped. It then marks the document as read; a failed mark is retried by the next run. The document stands in the name of the penningmeester who connected; the audit record names the source `recommand`. Stored documents wait in Te verwerken.
- **Scopes and Peppol IDs (#1236, #1245).** OpenCash asks exactly `exchange.documents.read exchange.documents.mark_as_read exchange.companies.read exchange.webhooks.write exchange.webhooks.delete` (owner, 2026-12-20: a default beats a manual step). Each fetch reads the team's companies, and the page shows the `scheme:number` of each company that receives over Peppol; the first fetch starts at linking, so the ID shows at once.
- **Webhook (#1245).** OpenCash registers it itself (`POST /api/v1/webhooks`) with an address per connection and a 32-byte random secret, stored encrypted, and keeps Recommand's webhook id; a fetch without an id registers again. Unlinking deletes the webhook before it revokes the grant; a failed delete does not block the unlink, because a webhook left behind reaches a connection that no longer exists and is refused. A call is checked with HMAC-SHA256 over the raw body in `X-Signature` and only queues a fetch; its content never books anything.

## 6. Other owner decisions

- **Licence:** MIT, copyright OpenHospi, contributions under DCO 1.1 with a `Signed-off-by:` line (owner, 2026-12-16).
- **Verenigingen established in the Netherlands only;** no stichtingen, BVs, other legal forms or verenigingen van eigenaars, and a vereniging without KvK registration joins without the check (owner, 2026-12-14, 2026-12-18, #726; 4.3).
- **Fiscal scope:** BTW, VPB and the jaarrekening; no payroll, loonaangifte, kansspelbelasting or ANBI (owner, 2026-12-14). Payments to people get a register (6.1).
- **Reports only:** OpenCash never files with the Belastingdienst, so no Digipoort or SBR filing (owner, 2026-12-14).
- **Free forever:** financed by donations through Open Collective (<https://opencollective.com/opencashnl>) and a fiscal host, because Stichting OpenHospi has no bank account (owner, 2026-12-14, 2026-12-15). The stichting has no ANBI status and cannot get it (owner, 2026-12-20). Mollie serves only the verenigingen's own payments.
- **Languages:** Dutch and English, Dutch by default, each user chooses; German is not planned (owner, 2026-12-15). Typed message files `resources/js/lang/nl.ts` and `en.ts` without a library, so a missing key fails `npm run types:check`; numbers, dates and plurals through `Intl` (#14). The server shares `locale`; the session holds it and a signed-in user's choice is kept encrypted in `users.locale`. Validation messages are keys the page translates.
- **UI components (#133; owner, 2026-12-16):** shadcn/ui on Base UI, frame `sidebar-07`, brand from `assets/brand/tokens.css`; own code only for the money field (`resources/js/money.ts`, whole cents) and the account combobox. A paged list takes the shared `TableQuery` (`zoek`, `dir`, `page`, `per_page`) plus its own query struct with its `sort` and its facets as `name[]=value`; the server filters, counts, sorts and pages, and a facet counts the rows the search and every other facet keep with that value (`src/http/table.rs`, `resources/js/components/data-table/`; #1285, #1296).
- **No further legal checks of sources:** RJ 640 is not bought, and the terms of the KvK source, bedrijfsdata.nl, EUR-Lex and VIES are not read further (owner, 2026-12-14).
- **ASVS 5.0:** level 2 as the base, level 3 for keys and encryption, sign-in and sessions, and the tenant and admin boundary (owner, 2026-12-15). The recorded deviations are in 4.1 (13.3.1, 13.3.3) and 4.4 (6.3.3, 6.3.8).
- **Specifications are the oracle,** vendored under `docs/specs/` and pinned in `docs/VERSIONS.md`.
- **Findings in a source** become issues labelled `upstream-report` and `on-hold`; nothing is posted upstream yet (owner, 2026-12-15).
- **Te verwerken (owner, 2026-12-14, #71):** an imported line books only when the penningmeester confirms or changes the proposed booking (an open invoice, a Congressus invoice or batch, a Mollie transfer, or the last booking of the same IBAN), as one memoriaal on the line's date with kostenplaats and subkostenplaats. The page shows the bank balance, the ledger balance and the difference with the open lines. A boekjaar closes only when no line waits up to its last day; a line that cannot be placed goes, with a warning, to 2100 Nog te verwerken (`BVorTusTovTvp`, `BSchTusTovTvp` when credit). A trigger gives a line its booking once and refuses deletion. Each statement keeps its opening and closing balance and warns "sluit niet aan" on a gap. Every accepted upload is kept byte for byte, encrypted (`bank_files/<id>/original`, #402). A line on a cost or revenue account offers btw as Geld uit and Geld in do (#403, #459; Wet OB 1968 art. 15, 29, 34f). The page opens with a card per bank account; a card leads to `?rekening=<id>`, which shows only that account's waiting, foreign-currency and bank-changed lines, and an id outside the vereniging's bank accounts answers 404 (#1313, #1316).

### 6.1 Payments to people

OpenCash keeps a register "Betalingen aan personen" with warnings and computes no loon (owner, 2026-12-15).

- **Limits** per calendar year from the vendored Wet LB toestanden and Belastingdienst pages (Wet LB 1964 art. 2 lid 6 and 7): € 210 a month and € 2,100 a year in 2024 and 2025, € 220 and € 2,200 in 2026; an unpublished year is unknown, never guessed. The hourly norm (Handboek Loonheffingen §18.20) is € 5.75, under 21 € 3.40, in 2026. Supported from tax year 2024 (#72).
- **Fields:** payee, date, cents, months covered, kind, optional hours, a per-year "21 of ouder" flag, never a BSN.
- **Readers:** the bestuur, the kascommissie and the aspirant-penningmeester (owner, 2026-12-15, 2026-12-16).
- **Warnings:** not eligible (Wet Vpb 1969 art. 6), above a month or year limit, at 80%, rate above the norm, limits unknown.
- **UBD overview** only for an inhoudingsplichtige vereniging (Uitvoeringsbesluit IB 2001 art. 22a; UAVG art. 46).

## 7. Open questions

1. **Admin dashboard detail (D6)** and **confidential computing (D7)** of the key model wait on the owner ([research/tenant-data-protection.md](research/tenant-data-protection.md)).
2. **Fiscal host:** the collective applied to the Open Collective Europe Foundation on 2026-12-20; the application is under review, and Doneren stays "Binnenkort" until a host accepts. Whether the host holds Dutch ANBI status decides whether a donor can deduct a gift (Wet IB 2001 art. 6.33).
3. **bunq and Qonto** wait on a published format description (#41, #48).
4. **Legal questions** (no lawyer for now, owner, 2026-12-15; answers so far on #118), each waiting on the owner:
   - the stichting's address, KvK number, contact and signatory, the term if OpenCash stops, the retention at Google and Sentry, and the jurisdiction page (Data Act art. 28) in the verwerkersovereenkomst and the confidentiality statement;
   - who is responsible after the vereffening when there is no bewaarder (BW 2:24);
   - whether OpenCash is a hosting service under the Digital Services Act (Regulation (EU) 2022/2065 art. 11, 12, 18), which is not vendored;
   - who replaces the contact point for demands (4.14); until then any other bestuurslid takes one;
   - which user data Sv 126na and 126n compel, set in an AMvB that is not vendored;
   - on what ground the file of demands stays 7 years, and whether it holds criminal data (AVG art. 10; UAVG art. 31 to 33);
   - whether Sv 126nh applies after a demand under 126ng lid 2;
   - a review of the procedure and 4.14 once the Uitvoeringswet elektronisch bewijsmateriaal (Kamerstukken 36 905) is in the Staatsblad.

   - how a personal detail is removed when one must go and redaction (4.11) does not cover it: the owner decides at the first case (verwerkersovereenkomst art. 5 and 7);
   - a transparency report on demands comes only after legal advice (4.14).

   If one question ever goes to a lawyer, earlier deletion goes first.
5. **Reserve floor in months of costs** (4.8): a floor in euros is built; one in months of costs waits on the owner.
6. **Takeover without KvK registration** (4.3) goes through support@opencash.nl; what evidence the team asks for is not set.
7. **Congressus webhook right:** which Congressus right registering webhooks needs is unknown (upstream report #60).
