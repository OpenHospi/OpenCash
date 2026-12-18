<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Changelog

All notable changes to OpenCash are recorded here. The format follows
[Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/), and the
project uses [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).
Pull requests add fragments under `changelog.d/`; the release cut folds them in.

## [Unreleased]

## [0.1.2] - 2026-12-18

### Added

- The penningmeester, the aspirant-penningmeester and the kascommissie get Alle declaraties: every declaratie of a boekjaar with its submitter, amount, IBAN and status, filterable by status (#438).
- Instellingen, Rekeningschema lists the chart of accounts on its RGS codes. When a later RGS release is loaded, the penningmeester chooses a code for each account the release splits or drops and confirms the move; the new codes apply from the next boekjaar, and a boekjaar still open keeps the codes it started with (#523).

### Security

- Deleting a vereniging that left also erases its queued and failed jobs, failed jobs are removed after a week, the stichting's bestuur can start a deletion only for a vereniging that is leaving, and a deletion whose last step failed finishes when it runs again (OWASP ASVS 5.0 14.2.7, 2.3.1) (#519).

## [0.1.1] - 2026-12-18

### Added

- The penningmeester and the bestuur download everything of a boekjaar as one ZIP under Instellingen, Export en opzeggen: the ledger and the other tables as CSV, the reports as PDF, the documents under their docRef with an `index.csv`, a `LEESMIJ` in Dutch and English and a `MANIFEST.sha256`. Every export is in the audit log (#102).
- The penningmeester or the bestuur picks the last day before the vereniging leaves OpenCash under Instellingen, Export en opzeggen, after confirming that the vereniging keeps its records itself. For 30 days after that day, or 90 days after a vereffening ends, everything reads only and the export stays available; then a person of the OpenCash team deletes the vereniging's key first, then its data and documents (#104).
- The server tests a restore of the newest backup every month in a throwaway database and a throwaway OpenBao: it checks the migrations, the row counts, that every entry balances and that a synthetic canary still decrypts, removes both, and mails the team when a run fails or none passed in 35 days (#120).
- Rapporten has a Balans and a btw overview. The balans groups the accounts by kind, shows an overdrawn bank account as a schuld and the result in the eigen vermogen, and warns when the algemene reserve falls below the floor the penningmeester sets under Begroting. The staat van baten en lasten shows the resultaatbestemming below the result, and the PDFs of both end with lines for the bestuurders to sign. A btw-plichtige vereniging sees the omzet and the btw per rubriek of each tijdvak, with the lines behind each figure; OpenCash files nothing. A journal line takes only a btw-code the code table knows (#126).
- Going back to an earlier release is the same one-command Deploy run with the older version. The deploy refuses a release older than a migration the database already ran, and the server keeps running the current version; going back across a migration means restoring a backup (deploy/hetzner/README.md, "Deploying and going back") (#128).
- The penningmeester marks a btw tijdvak as aangegeven under Instellingen, Btw en vpb, with the date of the aangifte, and can remove the mark. An aangegeven tijdvak takes no new entry with a btw-code and no btw status that starts inside it; entries without btw still go in (#152).
- Every member hands in a declaratie with its receipt, date, amount, description and IBAN, and gets an e-mail for it. The penningmeester approves it, which books the cost on its kostenplaats against Te betalen declaraties with the receipt, or rejects it with a reason; a bank line that repays it is proposed in Te verwerken and closes it. Btw on a receipt is deducted only when the penningmeester marks it as an invoice (Wet OB 1968 art. 34d and 35a) (#35).
- The OpenCash team has an admin dashboard on its own host, `admin.opencash.nl`, that shows the review queue of pending verenigingen and the metadata of each one (name, sign-in link, status and the number of users, entries and documents), never their bookkeeping. People of OpenHospi's Google Workspace sign in there with Google; the security group `opencash-admin-support@opencash.nl` gives the support role, `opencash-admin-bestuur@opencash.nl` the bestuur role, which also suspends a vereniging and starts its deletion. Every admin action goes to a hash-chained, append-only admin log, and the dashboard reads through its own database user `opencash_admin`, which has no right on any ledger, document, key or person table (#418). Operators set `DB_ADMIN_URL` and `ADMIN_HOST` (the server refuses to start without them), the five `ADMIN_GOOGLE_*` and `ADMIN_GROUP_*` settings for the sign-in, give `opencash_admin` a password and add it to `pg_hba.conf` (deploy/hetzner/README.md). A local server without `ADMIN_HOST` serves the dashboard under `/admin` (#366).
- The public pages arrive rendered on the server: the release carries the SSR bundle and the server runs it as `opencash-ssr.service` on 127.0.0.1:13714, so a visitor or a search engine gets the page text before any JavaScript runs (#389).
- OpenCash keeps every bank statement file you upload in Te verwerken as it came, encrypted under your vereniging's key, for the archive and the full export (#402).
- Te verwerken books the btw of a bank line: a btw-plichtige vereniging picks the tariff, or types the btw amount from the invoice, when it books a bank line on a cost or income account, as Geld uit and Geld in do (#403).
- Security reports can go to security@opencash.nl; /.well-known/security.txt names it as the first Contact, before the GitHub private advisory form (#420).
- A new page, /juridisch/export, lists the columns and formats of every report export, the switching steps and where the data is kept (Data Act, Regulation (EU) 2023/2854, art. 25, 26 and 28); the verwerkersovereenkomst and the privacy statement link to it (#423).
- The server backs up OpenBao within minutes of every new vereniging key, rotates the OpenBao audit log daily with 90 days kept, and builds from a cloud-init file of about 17 KiB, with every file it writes under `deploy/hetzner/root/` (#425).
- Browsers report Content-Security-Policy violations to `/api/csp-report`; the server logs only the directive and the blocked origin. Releases build the browser Sentry DSN from the repository variable `VITE_SENTRY_DSN` into their assets (#430).
- A user who lost every passkey recovers the account from the vereniging's sign-in link with one of the recovery codes and a 6-digit code e-mailed to the account's address (10 minutes, 5 attempts), then makes a new passkey; the user, the penningmeester and, for a penningmeester, the bestuur get a notice (NIST SP 800-63B-4 4.2.2.2, OWASP ASVS 5.0 6.4.4) (#442).
- The recovery-codes page asks to add a second passkey or security key (#442).
- The penningmeester resets the passkeys of a member who lost them and has no recovery code: the passkeys and recovery codes stop working, every session ends and a new invitation keeps the role. A penningmeester's own reset is proposed by a bestuurslid and confirmed by a second; the person and the bestuur get an e-mail (OWASP ASVS 5.0 6.5.6, 6.3.7) (#443).
- The penningmeester can require a hardware security key, or another passkey without a backup, for every role; the passkeys page shows whether each passkey can be backed up as well as whether it is (#444).
- A sign-in from a browser you have not signed in from in the last 90 days sends you an e-mail with the time of the sign-in (OWASP ASVS 5.0 6.3.5) (#445).
- Te verwerken books the btw of a credit note or a refund: money in on a cost account lowers the voorbelasting, and money out on an income account lowers the btw owed, in the period of the bank line (#459).
- A Content-Security-Policy violation now also reaches Sentry as a summary that holds only the directive and the blocked origin (#467).
- The bestuur role of the admin dashboard lifts the suspension of a vereniging, with a reason that the admin log keeps; the vereniging returns to the status it had before the suspension, active or pending (#472).
- Rejected declaraties lose their receipt and IBAN 12 months after the rejection, when the OpenCash team runs the removal for a vereniging; the decision and its reason stay (#506).
- Approving a declaratie warns, as the booking form does, when its cost takes the chosen kostenplaats past the warning threshold or over budget (#508).
- The balans and the staat van baten en lasten show the figure of the prior boekjaar beside each line and total, on screen and in the Excel, CSV and PDF exports. A first boekjaar compares its balans with its beginbalans; without a prior year the column stays empty with a note (#88).
- You can report an accessibility barrier by e-mail to support@opencash.nl, without a GitHub account; the accessibility statement on /juridisch/toegankelijkheid now describes the application as it runs and how it is tested (#9).

### Changed

- When the penningmeester revokes or changes someone's role, or the bestuur confirms a new penningmeester, that person is signed out everywhere, and their next sign-in carries the new role (OWASP ASVS 5.0 8.3.2) (#414).
- The privacyverklaring and the privacy statement now name the team's confidentiality statements and the record of demands from authorities, with their legal basis and retention, and Google Workspace for Drive as well as e-mail. Bijlage I of the verwerkersovereenkomst has an optional field for the vereniging's functionaris gegevensbescherming (#466).
- Corrigeren shows the btw rubriek of each line, read-only, so you see what the correction does to the aangifte. A correction also keeps the RGS mutatie code of a line on a balans account, such as a toevoeging to a reserve (#489).
- The bestuur of the stichting gives a reason for every suspension of a vereniging, as for lifting one. The reason is kept beside the hash-chained admin log, so it can be erased without breaking the chain, and the dialog asks to leave personal data out of it. A rejected vereniging can no longer be suspended, and the dialog that starts a deletion stays open to show why the server refused it (#490).
- Leaving OpenCash takes two bestuursleden: one proposes the end date and a second confirms it, and the bestuur withdraws it until that day. When the backups of a deleted vereniging have expired, the bestuur of the day the end date was set and the address of the signup get a confirmation by e-mail. The deletion also removes the vereniging's sessions and the reasons of its suspensions (#494).
- The full export streams file by file, holds the btw overview of each tijdvak for a vereniging that pays btw, and the aspirant-penningmeester may download it (#494).
- A proposal to reset the penningmeester's passkeys expires after 7 days without a second bestuurslid's confirmation, and the bestuurslid who proposed it can withdraw it until then; both are in the audit log (#500).

### Fixed

- After signing out, or after a session ends, the browser's back button no longer shows a page of the ended session: OpenCash encrypts its pages in the browser history and the sign-in page discards the key (OWASP ASVS 5.0 14.3.1) (#414).
- A new server built from `deploy/hetzner/cloud-init.yaml` now has `opencash_owner` as the owner of the database, migrates as that user, starts its backup, scheduler and certificate timers at first boot, and checks the deployed version through nginx's host name (#428).
- The recovery codes fit their card on a phone, without scrolling the page sideways (#456).
- A correction keeps the btw rubriek of the lines it corrects, so the btw overview of the tijdvak shows the corrected btw instead of losing it with the reversal (#464).
- The documented production database restore now restores into a new database and swaps it in by name, so a failed restore leaves the live database untouched and no table of a later migration survives (#467).
- The reports of a closed boekjaar keep the RGS codes its accounts had when it closed, so changing an account's RGS code later no longer moves its balans, staat van baten en lasten or btw overview. The balans has headings for the RGS groups BOdb, BVfi and BEga (#495).
- A long passkey name wraps on the Passkeys page, so the row's actions button stays beside it on a phone. A proposal to reset the penningmeester's passkeys that nobody confirmed within 7 days is now recorded as expired in the audit log within the hour, for every vereniging (#505).

### Security

- Every page carries a Content-Security-Policy: scripts run only with a nonce made for that request, and no other site can frame OpenCash (#428).

## [0.1.0] - 2026-12-17

### Added

- OpenCash sends mail through Google Workspace's SMTP relay with `MAIL_MAILER=smtp`, over STARTTLS on IPv4 only, with `Reply-To: support@opencash.nl` on every message; set `MAIL_HOST`, `MAIL_PORT` and `MAIL_REPLY_TO_ADDRESS`, and `RESEND_API_KEY` is gone (#109).
- Each vereniging's data is kept apart by PostgreSQL row-level security: a query without a vereniging finds nothing, and the admin database user reads none of it. The OpenCash team creates a vereniging and its first penningmeester with `vereniging:create`; the bestuur gives roles, a second bestuurslid confirms a new penningmeester, and a bestuurslid cannot join the kascommissie (BW 2:48 lid 2). Operators create the `opencash` and `opencash_admin` roles from `database/roles.sql` and connect as `opencash` (#121).
- Each vereniging's names and e-mail addresses are stored encrypted with AES-256-GCM under its own data key, which OpenBao wraps; operators set `OPENBAO_ADDR` and `OPENBAO_TOKEN`, and the app refuses to start without them (#122).
- Journal entries that always balance and never change once posted: each is numbered without gaps in its boekjaar, refused in a closed boekjaar, corrected by a reversing entry, and a line on a result account carries a kostenplaats, Algemeen by default (BW 2:10 lid 1, AWR art. 52 lid 1) (#123).
- Every role change (a grant, a proposed or confirmed penningmeester, the right to book) leaves a record in a per-vereniging audit log, written in the same transaction. PostgreSQL chains each record to the previous one by SHA-256 and refuses to change or delete one; `audit:verify <vereniging>` reports the first broken link. The records hold ids only, no names or other personal data (#125).
- The penningmeester enters a begroting per boekjaar under Instellingen, Begroting: begrote baten and lasten per kostenplaats and one line Onvoorzien. A version stays voorlopig until the date the ALV adopted it is recorded; after that it never changes and a herbegroting starts as a copy. The Kostenplaatsen report sets the begroting against the realisatie with the difference, shows the versions side by side, and exports to Excel, CSV and PDF; each kostenplaats shows its budget and what is left, and the Overzicht shows the lasten against the begroting (#127).
- OpenCash runs on one Hetzner server built from `deploy/hetzner/cloud-init.yaml`, with TLS 1.3 and the X25519MLKEM768 key exchange to the browser, nightly encrypted backups on the server and in Nuremberg, and a Deploy workflow that installs an attested release and checks its version at `https://opencash.nl/api/version` (#128).
- The app has a new look in the OpenCash colours and font, light and dark: a sidebar that folds down to icons and opens as a drawer on a phone, with the vereniging at the top and your user menu at the bottom. Forms show their errors at each field, amounts are typed as in Dutch or English and kept in whole cents, accounts are found by number or name, and dates and amounts follow your language (#133).
- OpenCash shows its pages in Dutch or English. Dutch is the default, and a button on each page switches to the other language for the rest of the visit (#14).
- The invitation and the notice of a reopened boekjaar arrive as designed e-mails in the OpenCash brand, with a plain-text part beside the HTML; set `MAIL_LOGO_URL` to the logo PNG the app serves at `/mail/opencash-lockup.png` (#172).
- Every booking line on a result account carries a kostenplaats (cost centre), and a kostenplaats can be marked "Is een commissie". The mark only groups commissies in the overview: it gives nobody a role, access or rights, and the roles stay penningmeester, bestuur and kascommissie, one per person (#188).
- Subkostenplaatsen under a kostenplaats ("210.01 Borrel november"): the penningmeester turns the layer on under Instellingen, Kostenplaatsen; whoever may book adds, renames, renumbers and switches them on or off, and removes one that no booking line carries. A booking line may carry a subkostenplaats of its own kostenplaats, which the database enforces, and a correction keeps it. The default chart of accounts gains 1425 Vooruitontvangen deelnemersbijdragen (RGS `BSchOpaNbi`) (#188).
- Every kostenplaats has a three-digit number, unique in the vereniging (Algemeen is 100), and an "Actief" switch: an inactive kostenplaats stays in the reports and can be made active again. A kostenplaats that booking lines use cannot be deleted, and Algemeen cannot be made inactive (#194).
- A new read-only role, aspirant-penningmeester (treasurer-elect), reads the whole bookkeeping of the vereniging and changes nothing; the database refuses that it books, and it needs the same second factor as the other full-ledger roles (#198).
- The settings page Gebruikers en rollen lists every user of the vereniging with the role in force. The penningmeester changes or revokes a role from the row menu; a revoked user stays a member who submits declaraties, and the vereniging always keeps at least one penningmeester. A bestuurslid proposes a bestuurslid or the aspirant-penningmeester as penningmeester and a second bestuurslid confirms it. Every change is in the audit log (#204).
- The penningmeester enters the beginbalans of the first boekjaar under Boekingen, one saldo per balans account, posted as one opening entry on the boekjaar's first day once debit equals credit; every role reads it, and the Grootboek opens each account with it (#224).
- The penningmeester and every bestuurslid invite someone by e-mail under Gebruikers en rollen, into the bestuur, the kascommissie (with the date of the ALV), as aspirant-penningmeester or as a member who only submits declaraties, and send an open invitation again, which voids the earlier link (#225).
- The penningmeester records the btw status with its ingangsdatum (btw-plichtig, KOR or niet btw-plichtig) and switches vpb, voorraad and boekverkoop under Instellingen, Btw en vpb. The btw, vpb, voorraad and boekverkoop accounts show only when the status asks for them, and turning on boekverkoop enables its accounts (#256).
- A line on a balans account can carry its RGS mutatie code (such as a toevoeging or onttrekking of a reserve, or an investering in inventaris), so the verloop of the reserves and the vaste activa can be read from the lines. The database refuses a code that does not belong under the account's RGS code, and a reversal keeps the code (#263).
- Every passkey has a name. Adding one proposes a name from your device ("iPhone", "Mac", "Windows") that you can change, and "Naam wijzigen" in the ⋯ menu renames it (#266).
- The penningmeester, and a bestuurslid who may book, adds, renames, renumbers, deactivates and removes kostenplaatsen on Instellingen, Kostenplaatsen, and marks one as a commissie; a new one gets the next free ten in its group, and the penningmeester names the groups per range of a hundred (#268).
- Boekingen lists the entries of a boekjaar, and the penningmeester books Geld uit, Geld in, an Overboeking or a Memoriaal there: the account picker finds an enabled account by number or name, a line takes an active kostenplaats and subkostenplaats, Geld in and Geld uit get their kas or bank line from OpenCash, and Boeken waits until a memoriaal balances (#269).
- A booking form can be saved as a concept that only its author sees: Concepten under Boekingen counts and lists them, a concept opens its form again, changes or goes away freely, and Boeken posts it as an entry with a number and removes the concept (#270).
- An entry opens as its own page with who posted it and when, its lines and its correction links, and Corrigeren posts the reversal and the corrected entry in one go with a required reason; the original never changes (#271).
- Rapporten shows the Grootboek with a page per account (beginsaldo, every line with its running saldo, eindsaldo), the Saldibalans, the Staat van baten en lasten and the kostenplaatsen with baten, lasten and saldo, per subkostenplaats on the page of each kostenplaats, for the boekjaar you pick. Every role reads them (#272).
- Boekingen has a search field: it finds the entries of the selected boekjaar whose description or number holds what you type, ignoring case (#273).
- A btw-plichtige vereniging picks 21%, 9% or no btw on each line of Geld uit and Geld in; the amount includes the btw, and OpenCash books the btw, rounded to cents, on Te vorderen btw or Te betalen btw with its rubriek (#302).
- Every report under Rapporten goes to Excel, CSV and PDF from its Exporteren menu, for the boekjaar you picked. Text that a spreadsheet would read as a formula gets a quote in front (#303).
- Overzicht shows the saldo of bank and kas, the result and the lasten of the boekjaar, a block per commissie, the last entries and your own concepten, all computed by the server; a member without a role sees none of the books (#324).
- Overzicht shows Te ontvangen, the open saldo of the debiteuren on today's date, and gives the kascommissie its own read-only view: the saldibalans beside the boekjaar before and the contributie booked (#327).
- The chart of accounts keeps its postings readable: an account with postings is never deleted and stays on its balans or result side, it is disabled only when no open boekjaar shows a balance on it (merge two accounts with a transfer entry), and each boekjaar records its RGS version and keeps the RGS code of every account once it closes, so a new code applies to open boekjaren only (#33).
- A new vereniging starts with the default chart of accounts for studie- en studentenverenigingen: 86 accounts on RGS 3.9, 73 of them on. Every account carries a number of the vereniging's length (4, 5 or 6 digits, unique, also when disabled) and a bookable RGS code from the full RGS 3.9 list; the penningmeester adds, renames, translates, renumbers, disables and lengthens the numbers, and may link a kas or bank account to a kostenplaats (#33).
- A booking line with btw takes the btw amount from the invoice: the field starts at the amount the tariff gives, and a typed amount more than a cent away from it asks for a reason, which stays with the booking (#330).
- The penningmeester attaches the source document of the beginbalans, such as the signed balans of the year before, to the opening entry; every role opens it from the beginbalans and from the entry (#340).
- A document still to link takes the amount, date and counterparty its uploader types; OpenCash proposes the waiting bank line with that amount nearest the date, and linking books the line and attaches the document in one go. The archive filters on counterparty (#344).
- An invited person gets the role when their first passkey accepts the invitation, the first penningmeester included; sending and resending invitations is limited to 20 per user per hour and 100 per vereniging per day (`INVITATION_LIMIT_PER_USER`, `INVITATION_LIMIT_PER_VERENIGING`), and a pending vereniging may send its one invitation again (#354).
- A member who already has a passkey accepts a role invitation through its link by signing in with that passkey; the link works once (#372).
- A landing page on opencash.nl in Dutch and English: what OpenCash does, who it is for,
  privacy and security, free and open source, and the way to sign in. A signed-in user who
  opens it goes to Overzicht (#373).
- The Handleiding for verenigingen, in Dutch and English, and the technical documentation are published at docs.opencash.nl (#376).
- The app renews its OpenBao token every day and the backup renews its token at every run, so neither expires after its 768-hour period; a refused renewal mails the team. Write the `opencash-app` and `opencash-backup` policies again on a running server, because both now grant `auth/token/renew-self` (#377).
- The team gets an alert when https://opencash.nl/up stops answering (an issue opened by a GitHub check every 15 minutes) and a mail to ops@opencash.nl when no backup finished in 26 hours. The server mails ops@opencash.nl by default and asks Let's Encrypt for support@opencash.nl (#378).
- OpenCash warns when a kostenplaats has booked the share of its begrote lasten that the penningmeester sets under Instellingen, Begroting (80% by default), and marks it over budget above 100%. The warning shows in the Kostenplaatsen report, on the kostenplaats page, on the Overzicht card and as a note under the booking form, and it never blocks a booking (#391).
- The public site on opencash.nl grows to the pages Functies, Veiligheid en privacy, Over
  OpenCash and Contact, the legal texts (privacyverklaring, verwerkersovereenkomst,
  toegankelijkheid, kwetsbaarheid melden) rendered from their repository files, and a footer
  with the stichting's details. It serves /.well-known/security.txt, sitemap.xml and
  robots.txt (#398).
- The language is chosen from a menu that lists every language by its own name, on the public
  site, on the sign-in pages and in the user menu (#398).
- The backup bucket answers only the server's own IPv4 address and IPv6 /64, through a bucket policy the owner applies from the server; restoring on another host starts with resetting that policy (#408).
- Each vereniging has its own boekjaren, starting on the date `vereniging:create` now requires (BW 2:10a); a first or transition year may be shorter or longer with the date of the founding or the statuten change. The penningmeester closes a boekjaar, reopens it with a reason that is mailed to the bestuur, and records the ALV that adopts it, after which it is final. Btw-tijdvakken follow calendar quarters, or boekjaarkwartalen for a twelve-month boekjaar that is not the calendar year (Uitvoeringsregeling AWR 1994 art. 25 lid 2) (#46).
- Documenten keeps receipts and invoices, PDFs or photos up to 10 MB, encrypted under the vereniging's own key: upload them before there is a booking and book from them, or add one to a posted entry, which then shows its pages beside the lines. A photo is encoded again without its metadata, a PDF is kept byte for byte (BW 2:10 lid 4), and a document of a posted entry cannot be deleted (#47).
- Under "Mijn account" you see your passkeys and can add another one or remove one. Each change asks you to sign in with a passkey first, and you and the penningmeester get an e-mail about it (#66).
- Sign in with a passkey. `vereniging:create` e-mails the first penningmeester a link that works for 24 hours and once; it confirms the address, enrols a passkey with user verification and shows 10 recovery codes once. Each vereniging has its own sign-in link at `/v/<slug>`; the e-mail page answers every address with the same passkey prompt. Signing in starts a new session, which ends after 30 minutes idle or 8 hours, and users can sign out here or on every device. Operators keep `SESSION_DRIVER` on the server (`database` or `redis`); the app refuses to start with cookie sessions (#66).
- The penningmeester registers the vereniging's bank accounts and uploads camt.053 statements into Te verwerken: each line is stored once, a statement of an unknown account or in another currency than the euro is refused, a gap between statements is a warning, and each line is booked against the bank with a proposal from the last line of the same counterparty. A boekjaar does not close while a line of it waits (#71).
- Each release publishes a Linux tarball for aarch64 and one for x86_64, each with the binary, `public/` and `resources/views/`, an SPDX SBOM and `SHA256SUMS`, with build provenance and the SBOM attested; check them with `gh attestation verify` (`docs/release.md`) (#74).
- The server checks the OpenBao audit log every five minutes and mails `ALERT_TO` on a refused request, a token other than the app's or the backup's, or a `sys/` path the backup does not use (`openbao-watch.timer`) (#96).

### Changed

- The draft privacy statement and verwerkersovereenkomst on opencash.nl name Stichting OpenHospi's KvK number, place and contact addresses (privacy@opencash.nl, support@opencash.nl) and state how long each kind of data is kept (#115).
- `/api/version` reports the version of OpenCash as `{"version":"…"}` and no longer the framework's version (#128).
- Outbound TLS connections (PostgreSQL, Redis, Sentry and the HTTP client) offer the post-quantum hybrid key exchange X25519MLKEM768 (RFC 10024) first and still connect to a server that only supports X25519 (#18).
- The btw report lays out its rubrieken and their labels as the Belastingdienst ODB package of the tijdvak's year defines them, generated from the vendored package (#212).
- Every server failure, not only a panic, reaches Sentry, with its error type, status and stack frames only; the error message stays out because it can hold bookkeeping or personal data (#217).
- `vereniging:create` builds the default sign-in link from the name without accents: "Café Noir" gets `/v/cafe-noir` (#219).
- OpenCash is now licensed under the MIT License instead of the GNU Affero General Public License, version 3. OpenHospi remains the copyright holder. Contributions come in under the Developer Certificate of Origin 1.1 instead of a Contributor License Agreement: every commit carries a `Signed-off-by:` line (`git commit -s`) (#231).
- The first boekjaar of a vereniging may start on its founding day; every later boekjaar starts on the first of a month. Its first btw tijdvak is the calendar quarter or month that holds the founding day (#276).
- A Dutch IBAN must be 18 characters, with a bank code of four letters and ten digits, as the NL entry of the SWIFT IBAN Registry gives it (#281).
- The database cache pool has its own size, `DB_CACHE_MAX_CONNECTIONS` (default 4), apart from `DB_MAX_CONNECTIONS`. `docs/operations/database.md` shows how to keep every process within PostgreSQL's `max_connections` (#308).
- The Grootboek page of an account narrows to a month, one kostenplaats or uncorrected entries, and its saldi follow the choice. The kostenplaatsen report shows the named groups per hundred as headings. The Saldibalans shows an earlier boekjaar's result that is not yet appropriated on 0590 Resultaat boekjaar instead of on a row of its own (#325).
- The Staat van baten en lasten groups its accounts under their RGS category, with headings such as Opbrengsten, Bedrijfskosten and Financiële baten en lasten, on the page and in the export (#329).
- Overzicht has the Boekjaar select of the reports, and its figures, commissies and last entries follow the chosen boekjaar; the report tables start with their header row, and the booking type tabs fade out at their end on a narrow screen (#343).
- Every new release starts the Deploy workflow, which waits in the `production` environment for its reviewer; nobody starts it by hand after a release (#379).
- Cookies and sessions are always encrypted with AES-256-GCM, and the app refuses to start when `APP_CIPHER` names another cipher. Existing sessions made under AES-256-CBC end once, so everyone signs in again (#380).
- The recovery-codes page offers "Downloaden" (a text file with the codes, the vereniging and the date, made in the browser) and "Kopiëren", and "Verder naar OpenCash" stays disabled until the codes are downloaded or copied (#66).
- Signing in takes fewer clicks: the e-mail page offers your passkeys in the field's autofill, and the passkey page and the vereniging's own link ask for the passkey as they open. "Opnieuw proberen" appears only when that first request fails. The sign-in, passkey, enrolment and recovery-codes pages show their title, the control and at most one short line (#66).
- The app refuses to start when `OPENBAO_ADDR` is plain http, except to a loopback address under `APP_ENV=local` or `testing` (ASVS 5.0 12.3.1); set an `https://` address on every server (#96).

### Removed

- The hourly demo task of the scaffold no longer runs on the server (#220).

### Fixed

- The e-mail that tells the bestuur a boekjaar was reopened now waits on the queue with ids and the encrypted reason only; the names and e-mail addresses are decrypted when it is sent (#149).
- A passkey answer the browser sent in the wrong shape now shows the "passkey refused" message instead of a bare error page (#162).
- On a phone each recovery code stays on one line (#168).
- Kostenplaats names are encrypted under the vereniging's own key, and existing names are encrypted when you migrate. The standard kostenplaats Algemeen can no longer be deleted (#196).
- The btw tijdvakken come from an aangifteschema per vereniging: calendar quarters, or boekjaarkwartalen for a twelve-month boekjaar that is not the calendar year, and from an ingangsdatum on a month or a quarter as the aangiftebrief lists it. A tijdvak always holds whole calendar months and runs on past the end of a boekjaar, so a boekjaar now starts on the first day of a month (#234).
- Request traces sent over OTLP no longer carry `code.file.path`, the source path on the machine that built OpenCash; the module name and line number still place the code (#286).
- A btw account stays in the pickers and the chart after btw-plicht ends while it holds a balance in an open boekjaar, so the last aangifte can be settled, and a reversal keeps the RGS version of the mutatie code it reverses. The btw settings no longer offer a yearly tijdvak (#305).
- The settings pages fit a phone: the sections become a select, and Gebruikers en rollen stacks the role under the name so every row action stays in reach. The btw form starts from the current status, and a vereniging without one reads "Vanaf het begin" (#316).
- On a phone, a long e-mail address on Gebruikers en rollen wraps after its @ and its dots instead of in the middle of a word (#321).
- A correction of the beginbalans keeps the RGS mutatie code Beg on its reversal and its new lines, and the Grootboek opens each account with the corrected beginsaldo instead of showing the correction as a movement in the year (#346).
- The reason a closed boekjaar was opened again is kept, encrypted, with who did it and when; the notice to the bestuur reads it from there (#351).
- Outside local development the server also refuses to start when `DB_WRITE_URL` or a URL in `DB_READ_HOSTS` lacks `sslmode=verify-full`; give the writer and every replica URL a verified certificate before you upgrade (#364).
- Signing out in one tab sends every other tab of the browser to the sign-in page at once, and a tab whose session ended by a timeout or "Overal uitloggen" leaves when it comes back into view or when its time runs out (#401).

### Security

- Operators rotate a vereniging's Transit key (`keys:rotate`) and replace its data key with every encrypted field re-encrypted in batches (`keys:replace`), while the app keeps working (#150).
- Sign-in takes at most 10 requests a minute from one browser session and 60 from one network address; past that it answers "Te veel verzoeken" with the time to wait. The limits are `SIGN_IN_LIMIT_PER_SESSION` and `SIGN_IN_LIMIT_PER_ADDRESS` (#161).
- Request traces sent over OTLP name a request by its route template only: the filled-in path and every cache key stay out of the spans, so no slug, e-mail address or IP address reaches the tracing tool (#262).
- Behind the reverse proxy, the sign-in limit per client address counts each client again instead of all of them together. Set `TRUSTED_PROXIES` to the proxy's addresses or networks; a forwarded address from any other sender is ignored, and `*` is refused at startup (#283).
- A notice about a changed passkey reaches only people who hold their role now, one e-mail each in the language they last chose, and a change to the penningmeester's passkeys also reaches the bestuur. After adding or removing a passkey the session gets a new id, and you can end your other sessions in one step. The sign-in limit now holds for refused requests on the passkeys page and counts an IPv6 guest per /64. Challenges on the passkeys page expire after 10 minutes, and the page opens for a user without a passkey (#288).
- Only the database user `opencash_rekey` may rewrite the ciphertext of a posted entry or a linked document during a data key replacement; the app's own user cannot, whatever it sets. Operators run `CREATE ROLE opencash_rekey LOGIN NOSUPERUSER NOBYPASSRLS;` once on an existing server and set `DB_REKEY_URL` outside local and testing (#355).
- Account names and their English translation are encrypted under the vereniging's own key, like the names of kostenplaatsen. Rebuild your local database with `migrate:fresh` (#358).
- The app's database user `opencash` no longer owns the schema: `opencash_owner` owns the tables and functions and runs `migrate --database migrations`, so the app cannot disable a trigger or drop a policy. Before you upgrade, create `opencash_owner` from `database/roles.sql`, make it the owner of the database, set `DB_MIGRATIONS_URL` in the deploy step only, and rebuild the schema (`docs/operations/database.md`) (#363).
- Outside `APP_ENV=local` the server refuses to start unless `DATABASE_URL` sets `sslmode=verify-full`, so it never talks to an unverified database server; operators add `sslmode=verify-full` and `sslrootcert` to `DATABASE_URL`. `scripts/dev/postgres-tls.sh` makes a development CA and a certificate for a local PostgreSQL (#73).

[Unreleased]: https://github.com/OpenHospi/OpenCash/compare/v0.1.2...HEAD
[0.1.2]: https://github.com/OpenHospi/OpenCash/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/OpenHospi/OpenCash/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/OpenHospi/OpenCash/releases/tag/v0.1.0
