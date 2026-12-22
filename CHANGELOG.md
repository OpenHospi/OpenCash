<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Changelog

All notable changes to OpenCash are recorded here. The format follows
[Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/), and the
project uses [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).
Pull requests add fragments under `changelog.d/`; the release cut folds them in.

## [Unreleased]

## [0.5.0] - 2026-12-22

### Removed

- The audit log no longer keeps a hash chain or hourly anchors in OpenBao; it stays append-only in the database, and the export's `auditlog.csv` drops the `volgnummer` and `hash` columns. Operators write the new `opencash-app` policy on the OpenBao server after the deploy (`docs/operations/openbao.md`) (#1459).

### Fixed

- The same bank statement uploaded twice at once is stored once; the second upload no longer fails with a server error (#1466).

## [0.4.0] - 2026-12-21

### Added

- The manual shows four short instruction videos, in Dutch and English with captions: processing a bank statement, approving and paying out a declaratie, booking from a document and closing the boekjaar (#1375).
- Rapporten › ALV-overzicht puts the jaarstukken and the overview for the general meeting in one PDF or Excel download: a voorblad with the vereniging's logo, the balans and the staat van baten en lasten with the year before, the begroting against the realisatie per kostenplaats, the next year's begroting when entered, the toelichting with the leden's open items as one total, and a page with blank lines to sign (BW 2:48 lid 1). It replaces the Jaarstukken download on Jaarafsluiting. Every report PDF now uses OpenCash's own font and colours, with a page number in the footer (#1377).

### Changed

- The key figures and the commissie cards on the Overzicht open their report from anywhere on the card, which lights up on hover (#1423).
- The site says OpenCash is paid for by donations and sponsoring, and sends whoever wants to donate to the contact page (#1440).

### Fixed

- The Functies page no longer lists reading e-invoices and signing up as coming: both work. The Documenten part now names reading a UBL e-invoice as a purchase invoice, uploaded or over Peppol (#1431).
- A member who signs in through a proven domain of the association, holds no role and gives OpenCash no refresh token is now signed out at the first request once eight hours pass since the association's own sign-in last vouched for them, also in a session opened with a passkey, until they sign in there again (#1437).
- The Openstaande posten report and the btw overview write their dates in full in the heading and the file name ("Openstaande posten per 31 oktober 2026"), in Dutch and English. The yearly export keeps the btw tijdvak as sortable dates in its file names (#1445).

### Security

- The hourly audit-anchor check now also fails, and mails the team, when an anchored vereniging is gone without the exit or rejection deletion recorded in the admin chain (#1428).
- Admin requests now use their own OpenBao token, which opens an applicant's contact and reaches no vereniging's key; the hourly audit-anchor check accepts a vereniging gone through the exit flow only when its key is gone from OpenBao too, and lists the verenigingen as the admin's database user only (#1435).
- Blanking a page of a kept PDF now refuses a file whose internal streams unpack to more than 16 MB, and runs within the same time and slot limits as reading an upload, so a small crafted PDF cannot tie up the server (#1436).
- The applicant's name and e-mail address and the vereniging's general e-mail address, kept for the review, are erased 30 days after the signup is approved or rejected (#1439).
- An uploaded PDF is now refused when one of its streams unpacks to more than 200 MB, or one of its object streams to more than 16 MB, before it is read or drawn, so a small crafted PDF cannot take the server's memory (#1442).

## [0.3.2] - 2026-12-21

### Added

- The manual has a page on switching from Excel: start on the first day of a boekjaar and enter the beginbalans by hand. The page on switching from e-Boekhouden.nl now says to export the auditfile as version 3.2, per week or per month (#1376).
- Overzicht, the Account overdragen dialog and the handover of a penningmeester's account in Gebruikers en rollen show what is still open: bank lines and declaraties waiting, declaraties to pay, documents to link, your concepten, the open posten with their totals, the last statement per bank account and an ended boekjaar that is not closed yet, each a link to its list. The aspirant-penningmeester sees it too. Nothing has to be ticked and nothing blocks the handover (#1378).
- A bestuurslid can now withdraw the notice during the 30 read-only days after the end date, with "Opzegging intrekken" under Instellingen, Export en opzeggen; the vereniging is active again at once. A rejected, suspended or liquidated vereniging cannot (#1390).
- The admin page of a signup shows who applied: the applicant's name and e-mail address and the vereniging's general e-mail address, sealed under a separate key of the stichting for the review team. Privacyverklaring 1.1 says so. The contact goes with the applicant's account and with the vereniging (#1394).
- The RGS code picker in the chart of accounts, the XAF import and the move to a later RGS release shows each code with its description, under its heading, and finds a code by a word of its description. The chart of accounts shows the description under each account's code (#1396).
- Withdrawing the notice to leave OpenCash, before the end date or during the read-only days, now mails the bestuur and the vereniging's general e-mail address, in Dutch or English, with who withdrew it and that the vereniging stays active (#1416).

### Changed

- The Veiligheid page answers where the data is, what is encrypted, whether the OpenCash team can read along, sign-in, roles, backups, the audit log, leaving and the post-quantum connection, each with a link to the manual; every deploy and a daily check now require X25519MLKEM768 at opencash.nl and app.opencash.nl (#1379).
- A notice that asks you to act, such as the one about your signup under review, now has a light blue tint and its button on the right, beside the text; on a phone the button sits below it (#1393).
- The mail that confirms a signup's acceptance attaches the verwerkersovereenkomst and the gebruiksvoorwaarden as PDF documents in OpenCash's house style (logo, Plus Jakarta Sans, version and page numbers on every page) instead of Markdown files (#1406).
- Every card on Koppelingen lights up when you point at it and opens its page from anywhere on the card (#1421).

### Fixed

- A passkey prompt opens only when you click its button, a new one ends the one before, and a prompt Safari never shows can be started again. Every refused or cancelled passkey now says why (#1405).
- Overzicht shows the Te doen card also while the boekjaar has no entries yet, and the count of documents to link now equals the list Nog te koppelen on Documenten, which its line opens (#1413).
- Adding a passkey on the passkeys page takes two clicks, one for the passkey you hold and one for the new one, so Safari opens both prompts. A passkey prompt left open for more than 10 minutes says it expired and asks you to try again (#1417).

### Security

- Every hour OpenCash records the state of each audit log on its separate key server, where it can add a record but never change or remove one. A record deleted or changed afterwards, even outside OpenCash, now fails the check and mails the team. The Veiligheid page and the manual say so. Upgrade step: enable the `audit-anchors` engine and write the new app policy on the OpenBao server, as "The audit anchors" in `docs/operations/openbao.md` describes (#1410).

## [0.3.1] - 2026-12-21

### Changed

- A member who came in through a sign-in domain now loses access as soon as the association's sign-in provider disables them, also when signing in with a passkey. Without word from the provider for 8 hours, the passkey asks the member to sign in through the association first. Members added by invitation, a role or the Congressus member list are not affected (#1350).

### Fixed

- The "Inloggen met passkey" button on the sign-in page works again; it stayed disabled after the page loaded. A browser that cannot use passkeys shows why next to the button (#1372).
- The first page you open in the app arrives fully drawn from the server, as the public site already did, instead of staying empty until the browser has loaded the app (#1374).

## [0.3.0] - 2026-12-21

### Added

- The Handleiding explains the MCP-koppeling: switching it on, connecting Claude or another MCP client, what an app may do per role, and seeing and revoking connected apps. The info icons at the switch, on the consent screen and under Gekoppelde apps open that page (#1142).
- The Functies page names the MCP-koppeling under Koppelingen: Claude or another MCP client works within the user's own rights, off until the penningmeester switches it on, with a link to its manual page (#1143).
- An MCP client handles every item of Te verwerken the penningmeester handles in the app: it books a day of Mollie payments, the costs of a Mollie settlement and the btw of a Mollie invoice, marks a Mollie movement handled, books a Congressus direct debit or storno, writes off an uncollectible Congressus invoice, books a line in another currency at the euro amount given and marks the bank's changes to a booked line seen. `list_te_verwerken` now also lists the lines in another currency, the lines the bank changed and the Mollie movements to handle (#1283).
- Relaties can be searched by name, member number, IBAN or e-mail address, narrowed with filters on kind, open items and status that show their counts, sorted on any column up or down and paged 50 at a time; everything stays in the address. A relatie shows every line booked on it with its documents, the saldo after each line and the totals, for one boekjaar or all (#1285).
- Vaste activa lists every line without an asset with Activum maken, or Naar kosten under the activeringsgrens, and the booking forms hint when an amount sits on the other side of the grens (#1302).
- Signup asks the activeringsgrens, without a default (#1302).
- A purchase booked with Geld uit or from Te verwerken on an asset account makes the fixed asset in the same booking, with its name and years under the line (#1302).
- Allowing an MCP client asks a fresh passkey or issuer sign-in when you signed in more than 10 minutes ago, and the consent page shows the client's host first. A client may only send you back to an https address or to your own device. Uploads of documents, on the web and over MCP together, are limited to 200 an hour per user (#1318).
- An MCP client connected by someone who signs in through the vereniging's own issuer now loses its access as soon as the issuer stops admitting that person, also after the 8-hour sign-in has ended. When the issuer cannot confirm the person for 8 hours, or the vereniging removes its issuer, the client's access ends as well (#1319).
- A vereniging past its end date, rejected or suspended takes no write from an MCP client any more: every write tool answers that the vereniging reads only, the read tools still answer, and a suspended vereniging gets no new token. The database now refuses a new entry, declaratie, document or MCP write of such a vereniging, whichever path writes it (#1321).
- When you sign in again with Google to let an MCP client act for you, OpenCash gets a refresh token, so it learns within minutes when your Google Workspace disables you and ends the client's access. An ordinary Google sign-in asks no extra consent. An MCP client of someone who signs in only through an issuer that gives no refresh token, and who has no passkey, loses its access when that sign-in ends after 8 hours (#1348).
- Answering the MCP consent page counts toward the same limit of 20 a minute as opening it. The database refuses a new entry, declaratie, document or MCP write whose vereniging it cannot see open (#1349).

### Changed

- Under Beoordelen you decide on a declaratie in the queue itself: Goedkeuren or Afwijzen first, then the booking fields, each starting empty, or the reason open beside the bon, and the next declaratie follows; keyboard shortcuts make it quicker (#1287).
- A notice with a button, such as the XAF import on the Beginbalans page, shows the button beside its text on a wide screen and below it on a phone (#1288).
- Instellingen groups its pages under Vereniging, Boekhouding and Toegang en koppelingen, and every page follows one layout: a titled section beside its card, one Opslaan per card, and the add action at the top right. The logo moves into Algemeen and uploads as soon as you pick it; marking a btw-tijdvak as aangegeven moves to Rapporten, Btw; the hardware-key requirement moves to Inloggen; the Rekeningschema gets a search field and an Aan, Uit or Alle filter (#1297).
- The admin dashboard's Verenigingen and Opslag lists work like the other lists: search by name, sort on each column and pages of 25, 50 or 100; Verenigingen filters on status with a count per status (#1300).
- Boekingen works like Relaties: filter on kostenplaats, kind (Geld uit, Geld in, Overboeking, Memoriaal) and correction with a count per value, sort on any column and page 25, 50 or 100 at a time. The lines of a relatie filter on boekjaar and account and sort on date, with the totals of the lines kept (#1300).
- The Documenten archive and Alle declaraties work like Boekingen: search, filters with a count per value, sortable columns and pages of 25, 50 or 100. The archive filters on status and kostenplaats and sets a period and an amount in their own controls; Alle declaraties filters on status and on who submitted (#1300).
- Every list sorts names and descriptions as you read them: "Voorbeeld 4" before "Voorbeeld 12", without regard to capitals or accents (#1300).
- The lines of a grootboekrekening and of a kostenplaats work like Boekingen: search, filters with a count per value and pages of 25, 50 or 100. An account page filters on kostenplaats, correctie and a date range, and each page starts with the saldo before its first line; a kostenplaats page filters on subkostenplaats and rekening and sorts on each column (#1300).
- The short lists sort by a click on a column header: your own declaraties, the kas counts, Vaste activa, the tabs of Betalingen aan personen, Gebruikers en rollen, Kostenplaatsen, the Rekeningschema, Terugkerend, Concepten and Openstaande posten. The Rekeningschema keeps its rubrieken while it is sorted by number (#1300).
- The btw overview shows each rubriek in the whole euros the aangifte asks for, rounded in the vereniging's favour (omzet and btw owed down, voorbelasting up), with the exact amount beneath it where the rounding changed it. The total te betalen or terug te vragen follows from the rounded rubrieken, and the export carries both (#1309).
- Te verwerken opens with the bank account cards. Click a card to see only that account's lines, and click it again to see every line. Each line shows its first action (Boeken, Verwerken or Boeken als incasso), and Congressus, Mollie and recurring bookings follow below the bank lines, each only when something waits (#1313).

### Fixed

- The Handleiding and the English manual match the app again, CI fails when a manual screenshot drifts, Herhalen shows only to the penningmeester, a budget warning names itself in a tooltip, the settings page Bankrekeningen no longer promises a kas, and the Congressus help asks for the Webhooks right (#1286).
- Profiel shows your whole e-mail address on a phone; a long address wraps instead of being cut off (#1290).
- Turning on https on a server that already has a certificate now adds the new address to it instead of stopping at certbot's question (#1314).
- An MCP write tool now refuses an idempotency key the client already used with other arguments (`usedWithOtherArguments`) instead of answering the first call's result, so a second booking under a reused key is never lost without an error. OpenCash keeps the key as its SHA-256 only and deletes the stored writes once they are older than a grant lives (90 days) (#1320).
- The sign-in page no longer reports an error when a browser refuses to say whether it offers passkeys in its autofill (#1328).
- Someone who signs in only with Google and has no passkey now always signs in again at Google when connecting an MCP client, also right after signing in, so the client keeps working past 8 hours while Google still admits them. The server logs of the MCP client's messages never hold the tool arguments, whatever the log level (#1361).

## [0.2.0] - 2026-12-20

### Added

- Mijn account has its own Herstelcodes, Weergave and Sessies pages: see how many recovery codes are left and make a new set after a fresh passkey sign-in, pick the language and theme, and see where you are signed in with ending every other session (#1091).
- Mijn account opens on Profiel, where you change your name and your e-mail address. A new address asks a fresh sign-in, counts once you confirm the link sent to it, and the old address hears of the change. A member whose association syncs its members from Congressus sees both read-only and changes them in Congressus (#1091).
- The settings section Vereniging is a real page: the bestuur changes the vereniging's name and its address for notices, every bestuurslid gets a mail about the change, and the KvK number shows read-only. Instellingen now opens on this section (#1091).
- On a phone or tablet the public site's header shows a menu button instead of the squeezed tabs. It opens a side menu with the pages, the current one marked, the language switch and Inloggen; Escape or a link closes it. Desktop keeps the tabs (#1133).
- The Handleiding at docs.opencash.nl now covers every part of OpenCash in Dutch and English: signing in and signing up, bank statements and Ponto, Te verwerken, relaties, declaraties, documents, the kas, vaste activa, payments to people, Mollie, Congressus, btw and vpb, the jaarafsluiting, export and leaving, and security and privacy (#1134).
- OpenCash is an OAuth 2.1 authorization server for MCP clients: a client that identifies itself with a Client ID Metadata Document asks a signed-in user for consent and gets short-lived tokens for one vereniging, with PKCE S256, single-use 60-second codes, rotating refresh tokens that end after 14 days without use or 90 days in all, and RFC 7009 revocation. Nothing connects until the MCP-koppeling of the vereniging is on (#1136).
- The penningmeester switches the MCP-koppeling on or off under Instellingen, Koppelingen; the bestuur gets a mail on each change, and off disconnects every client of the vereniging at once. Each user sees and revokes their own connected apps under Mijn account, and the penningmeester sees and revokes every connection of the vereniging. A role change, a revoked role, a passkey reset and signing out everywhere end the person's connections too (#1137).
- The MCP server answers at `/mcp` as stateless Streamable HTTP of MCP 2026-07-28: a client with an access token of the vereniging reads its boekjaren and the user's own declaraties, only within the token's scopes and the user's role at the time of each call, on the official Rust SDK `rmcp`, with RFC 9728 resource metadata, a `401` or `403` challenge that names the scope, `Origin` and `Host` checks and limits per client address and per grant (#1138).
- The MCP server reads the ledger: the chart of accounts, the boekingen of a boekjaar with search and pages, one boeking with its lines and the names and links of its documents, the relaties with what is open, the kostenplaatsen with their begroting, Te verwerken with its proposals, the balans, the staat van baten en lasten, the kostenplaatsen report and the btw overview, and the declaraties of every member for the roles that read them, each within the role the app gives the user (#1139).
- An MCP client hands in a declaratie of the user with its receipt, keeps documents with or without a boeking and links a waiting document to a boeking, and books or skips the Congressus sale invoices of Te verwerken, each within the role the app gives the user. A file goes as base64 and is read and checked as an upload is, up to 10 MB (#1140).
- An MCP client connected with the write scope saves concepts, posts and corrects boekingen, books bank lines of Te verwerken and decides possible duplicates, adds and changes relaties, adds subkostenplaatsen, and approves or rejects the declaraties of members, each within the role the app gives the user and never on the user's own declaratie. A boeking posted this way shows "via" and the client's name, its audit record names the connection, a retried call with the same key changes nothing again, and a booking past a begroting waits for a reason (#1140).
- The sign-in screen and the choice between a passkey and your vereniging's sign-in link to account recovery ("Passkey kwijt?") (#1147).
- Koppelingen has a card Recommand (Peppol) in a new group Facturen: a vereniging with a KvK number or btw-id links its own Recommand team, and OpenCash fetches the e-invoices it receives over Peppol every day, at once on a webhook or when the penningmeester chooses Nu ophalen, into Documenten and Te verwerken as an uploaded e-invoice. Each Peppol document is kept once (#1155).
- The admin dashboard has a Storage page: per vereniging and boekjaar the number of documents and the encrypted bytes they take, with the median and a mark on a vereniging far above it (#1165).
- A Prijzen page on the public site says that OpenCash is free, what it costs to run each month, and what Mollie, Ponto and Congressus cost at the provider, with each price's source and the date it was checked (#1169).
- Aan de slag starts with "Overstappen van een ander pakket?" while the XAF switch is still possible, and the beginbalans offers the XAF first; the Handleiding has an Overstappen page with the export steps of Moneybird, e-Boekhouden.nl, SnelStart, Exact Online, eAccounting and Conscribo (#1177).
- Read an XAF 3.2 file when you switch from a package that still exports only 3.2, such as e-Boekhouden.nl or SnelStart (#1180).
- Carry over from the XAF every relatie with an open saldo on the switch date, with its open items, so Debiteuren and Crediteuren agree with the beginbalans from the first day (#1181).
- Read an XAF year that the package before split over a first file and continuation files: choose all files of the year at once (#1182).
- A vereniging that signed up without a KvK number can add it once under Instellingen, Vereniging: OpenCash looks it up, shows the registered name and place, and the number applies once the OpenCash team approves it (#1205).
- The documentation site opens with a search field, frequently asked questions and topic tiles, shows when each page was last updated, and ends every page with a way to report a mistake by e-mail or improve the page on GitHub (#1226).
- "Probleem melden" in the user menu sends a report to the OpenCash team through Sentry, with a screenshot on which the page is masked except its own navigation, titles, column headers and buttons (#1229).
- Every page of opencash.nl has an English address (`?lang=en`) next to the Dutch one, with language alternates, a link preview with an OpenCash image per language, structured data for the stichting and for OpenCash at no cost, a sitemap of both languages and a web app manifest; the app and the admin dashboard ask search engines to stay out, and the site loads faster on a phone (#1255).
- The admin review marks a signup as "Mogelijk dubbel" when it shares name and plaats, or the general e-mail address, with an administration or application and one of the two has no KvK number, and names the match (#1264).
- Documenten takes a received e-invoice (UBL, SI-UBL 2.0 or Peppol BIS Billing 3.0): OpenCash checks its totals, keeps the XML file as the source document, adds the supplier as a relatie and proposes the purchase booking with the VAT per rate for the penningmeester to confirm. The same e-invoice is kept once (#28).

### Changed

- The Congressus page under Koppelingen shows the member statuses the last member sync read, so opening it no longer calls Congressus (#1054).
- A new address for notices of the vereniging also tells the old address (#1091).
- The public site at opencash.nl describes what OpenCash does now: declaraties, the sign-in through the vereniging's own issuer, the btw overview, Congressus, Mollie and Ponto are no longer marked as coming, Functies has a section for declaraties and one for koppelingen, Veiligheid names the key vault on its own server, hosting in Germany, the post-quantum key exchange and the encrypted backups, and the model DPIA no longer speaks of a pilot or of one server for the database and the key vault (#1129).
- Saving or replacing the Congressus API key starts the member sync and the sale invoice sync at once, so the members and invoices show up without a click on "Nu ophalen" (#1151).
- The language switch is a quiet ghost button with a globe, the current language in its own words and a chevron (#1156).
- The home page and the Functies page of opencash.nl show the app itself in light and dark, on brand-colour panels with the OpenCash ring, and the phone menu offers signing in and signing up (#1156).
- Every page of the Handleiding and the English manual whose screen you have to find shows a current screenshot of it, in the page's own language (#1158).
- Signing up a new vereniging is closed until launch. The OpenCash team opens and closes it with the "Aanmelden open" switch on the admin dashboard; while it is closed, /aanmelden shows "Binnenkort" (#1159).
- Artikel 15 of the verwerkersovereenkomst now also says that the team, after contacting the bestuur, may remove files that do not belong to the administration, so it matches artikel 5 of the gebruiksvoorwaarden (#1160).
- Every kept photo of a receipt, and every drawn page of a PDF, is at most 400 KB: a grainy phone photo is encoded at a lower quality, or a little smaller, until it fits (#1166).
- Artikel 5 of the gebruiksvoorwaarden now says OpenCash stores the documents of the administration and is no general file storage, and that the team contacts the bestuur before it removes anything else (#1168).
- A payment through the Congressus profile in Mollie now always books on Debiteuren. Debiteuren leden is no longer offered for it, so no debiteuren account keeps a remainder after a member pays a contribution through Mollie (#1171).
- An XAF file of an older version, such as 3.2, is refused with its version and the request to export XAF 4.0, instead of a line number (#1178).
- A received e-invoice now proposes the btw that is shifted to the vereniging (verlegde btw in rubriek 2a, 4a or 4b, and an intracommunautaire verwerving in 4b) at the general tariff, with the same amount as voorbelasting, for the penningmeester to check. A prepaid or rounding amount is part of the proposal, so Crediteuren gets the amount due. The supplier becomes a relatie when the penningmeester books the invoice, no longer on upload, and an e-invoice without an XML declaration is accepted (#1192).
- Instellingen, Vereniging, the mails and the admin notice now call the address "Algemeen e-mailadres van de vereniging", the same label and hint as at signup (#1201).
- A camt.053 file is now at most 16 MB, enough for a year of daily statements of one account, and a ZIP file at most 32 MB unpacked. A file in a ZIP file over 16 MB is refused with a message that names the limit (#1202).
- OpenCash now draws the pages of a PDF when you view them and stores only the PDF, which takes about 40% less storage. The Documenten list shows the file type instead of a small picture; click the name to see the pages (#1210).
- The refusal to turn off Debiteuren while a Congressus profile is marked under Mollie now links to the Mollie settings (#1221).
- The aspirant-penningmeester reads the list of every connected MCP client, without revoking. Revoking a connection and switching the MCP-koppeling off also work in a vereniging that reads only. The connection lists name the scopes neutrally (#1223).
- Recommand: OpenCash registers its own signed webhook when you link and removes it when you unlink, and the page shows the Peppol ID of the team right away. You no longer copy an address and a key into Recommand (#1236).
- The vereniging's app moves to its own address, app.opencash.nl; opencash.nl keeps the public site and admin.opencash.nl the admin dashboard. The app's session cookie stays on app.opencash.nl, and one passkey works on every OpenCash address (#1243).
- Instellingen, Inloggen first asks how members sign in (passkeys only, Congressus, Microsoft 365, Google Workspace or another issuer) and shows only the steps of that choice, with the state at a glance; a new issuer is listed only after a test sign-in, which also links the penningmeester's own account (#1261).
- Connecting Congressus after its API key admits the members at once instead of after the nightly sync, domains belong only to a non-Congressus issuer, and the pasted list of invitations stays available while no domain lets everyone in (#1261).
- The lines of a booking take less room beside the document and on a phone: two or three fields a row, a subkostenplaats only under a kostenplaats that has them, and "Regel toevoegen" with the totals kept in view (#1274).
- The ⋯ menu of a kostenplaats and a subkostenplaats names its actions for what they do (Deactiveren or Activeren, Markeren als commissie or Geen commissie meer) instead of showing Actief and Commissie as checkboxes (#1289).
- The signup form names the notice address "Algemeen e-mailadres van de vereniging" instead of "Rol-adres voor meldingen", with an example and why it should not be one person's address.

### Fixed

- A member whose access ended can no longer sign in through account recovery, and removing the Congressus key ends the sessions of members the member list let in without a role (#1094).
- When a read through Ponto stops on an answer OpenCash cannot read, Te verwerken, Bankrekeningen and the Ponto page say so, where they said that Ponto could not be reached (#1107).
- A Congressus invoice a member pays through Mollie no longer leaves an open item on the member's relatie. Booking the invoice, or the next Mollie day, moves the paid part onto Debiteuren without a relatie, where the Mollie payment is booked (#1120).
- A line read through Ponto in another currency than the euro no longer stops the read of its account. It waits in Te verwerken with its own amount and currency, and the penningmeester books it at the euro amount they enter (#1124).
- A deploy now notices an edited migration: each release carries `migrations.sha256`, and `opencash-deploy` rebuilds the schema of a database without verenigingen, users, journal entries, documents or signups, and refuses the release when any of those holds a row (#1128).
- The Aan de slag hint for the first bank statement asks for a camt.053 file only, the format the import reads (#1148).
- Bijlage III of the verwerkersovereenkomst now says the key service runs on its own server, apart from the database, and no longer mentions a pilot (#1160).
- Marking the Congressus profile under Mollie no longer moves the Mollie payments from before the marking off the members' relaties. Those payments were booked like any other Mollie payment (#1170).
- The Handleiding's screenshot of a new booking books the receipt in two lines at 9% and 21% btw, as the receipt shows, and the documents beside a corrected entry and in the documents inbox match their amounts (#1185).
- The nightly backup now includes the documents and kept bank files, and the monthly restore test checks that every restored document has its files and that one opens with its vereniging's restored key (#1203).
- Ending your other sessions under Mijn account, Sessies asks you to sign in again first, with your passkey or through your vereniging, so a stolen session cannot sign you out everywhere else. After a change to your passkeys, **Andere sessies beëindigen** takes you to Sessies (#1215).
- Debiteuren can no longer be turned off while a Congressus profile is marked under Mollie, and marking the profile turns Debiteuren back on, so a payment through Congressus always has its account (#1221).
- Read in an XAF of the last closed year and one of the current year together when each is close to 32 MB, without a "too large" refusal for the form (#1247).
- Propose on a manual booking the relatie of the last history line from the package before, until a booking in OpenCash names one (#1247).
- The Congressus page under Koppelingen says when Congressus refuses the webhook for lack of a right, and the manual names the Webhooks right the OpenCash user group needs (#1262).
- Linking Recommand refuses a team in which no company receives on the vereniging's KvK number or btw-id, so another organisation's invoices never enter the books (#1263).
- On a phone every booking line shows its fields one under the other, so no category, kostenplaats or amount is cut off, and the kinds Geld uit, Geld in, Overboeking and Memoriaal sit in two rows (#1294).

### Security

- The camt.053 and XML Auditfile readers refuse a file that holds more elements than a real file of the largest size the reader takes (#1152).

## [0.1.5] - 2026-12-20

### Added

- In a bestuurswissel the new bestuur takes over the role accounts: Gebruikers en rollen can hand a role account over to a new person, who gets a fresh invitation to the same address and keeps the role, and it warns when fewer than two people hold the penningmeester or a bestuur role. The wissel itself needs no record of its own (#1009).
- The Congressus API key field says which rights the key needs (#1010).
- Declaraties, their payouts and bank lines name their relatie by themselves: the member of a declaratie, or the relatie of the bank line's IBAN with its open item. A bank line from an unknown IBAN adds its counterparty as a new relatie with one click (#1028).
- A Congressus invoice of a member, its direct debit and its write-off name the member's relatie, so the relatie shows what is still open (#1029).
- A bank line read through Ponto that the bank corrects afterwards takes the new date, amount and text while it waits in Te verwerken. A line already booked keeps its values, and Te verwerken names what the bank changed, with a link to its entry, until the penningmeester marks it seen (#1036).
- Bankrekeningen, Te verwerken and the Ponto page say why reading through Ponto stopped (the organisation is blocked, Ponto is unreachable or refused the read) with the time of the last read, and Bankrekeningen marks each account Ponto reads and one it no longer reads (#1037).
- Count a kas under Boekingen, Kas: OpenCash shows the difference with the books and books it on Kasverschillen with your reason, and the year-end checklist shows when each kas was last counted (#1057).
- The Congressus member list is the access list: a daily sync, and every signed member webhook from Congressus, turns the members of the chosen statuses (by default every status that is neither archived nor deceased) into relaties with their member number and IBAN, and, while "Leden mogen inloggen en declaraties indienen" is on, into users without a role who sign in through the vereniging's Congressus website without an invitation mail. A member who leaves those statuses loses access by itself and keeps the relatie, marked inactive. Under Gebruikers en rollen the penningmeester gives a member a role, which sends one invitation to make a passkey (#1074).
- Closing a boekjaar while year-end points on the Jaarafsluiting page are not ticked asks a reason, as a Mollie difference does. OpenCash keeps the reason encrypted with the number of open points, and the audit log records it. The points never block the close (#108).
- The jaarstukken now open their toelichting with the grondslagen: a sentence OpenCash proposes and the penningmeester may rewrite on the Jaarafsluiting page (#108).
- The Jaarafsluiting page downloads the jaarstukken of a boekjaar as one PDF to sign, one Excel workbook with a sheet per report, or a ZIP with a CSV per report: the balans and the staat van baten en lasten with the lines for the bestuurders to sign (BW 2:48 lid 1), the movement of each reserve and of the result (BW 2:378 lid 1), and the movement of the vaste activa per group (BW 2:368 lid 1). OpenCash adds no toelichting or bestuursverslag text (#108).
- A new Reserves report shows each reserve with its purpose, who decided it and when, and its movement per boekjaar (begin, additions, withdrawals, transfers, end, as BW 2:378 asks). The penningmeester can release a bestemmingsreserve or redesignate it on the decision date without touching the result, and can book the resultaatbestemming as one entry on the last day of the boekjaar. OpenCash proposes that entry: it withdraws the year's costs on a reserve's kostenplaats from that reserve (#108).
- A new Jaarafsluiting page lists the year-end points per boekjaar: kas geteld, voorraad geteld (only with stock), debiteuren checked, overlopende posten, afschrijvingen and resultaatbestemming. The penningmeester ticks them; every role that reads the books sees them. The page also shows the date by which the jaarstukken go to the ALV: six months after the boekjaar under BW 2:48 lid 1, or fewer months if the statuten say so. An extension the ALV grants is recorded with its date (#108).
- A verified sign-in domain has a switch, "Iedereen met een @domein-account mag declaraties indienen": with it on, everyone your Google Workspace or Microsoft Entra ID vouches for at that domain signs in and submits declaraties without an invitation (#1102).
- Without an issuer, the penningmeester or a bestuurslid can paste a list of e-mail addresses or pick a CSV file under Gebruikers en rollen; each new address gets one invitation without a role (#1103).
- Three Dutch models for a vereniging's own privacy records, linked from the Veiligheid en privacy page: a DPIA that opens with the check whether one is required, a paragraph about OpenCash for the vereniging's privacy statement, and a record of processing (AVG art. 30) for the bookkeeping, declaraties, payments to people and accounts (#116).
- Someone with an account at more than one vereniging under the same e-mail address switches between them at the top of the sidebar. The first switch to a vereniging asks that vereniging's own sign-in; switching back within the same session takes one click (#812).
- Connecting Mollie now subscribes to Mollie's payment and balance webhooks, so a new payment reaches Te verwerken sooner than the 15-minute pull. A call counts only with a valid Mollie signature, and disconnecting removes the subscription (#831).
- The Mollie card under Koppelingen shows the Mollie-saldo account beside Mollie's own balance, and the difference when they disagree. Closing a boekjaar while they differ at its end, or while Mollie cannot be reached, asks for a reason, which is kept (#832).
- The penningmeester can turn on Automatisch boeken for Mollie under Instellingen, Koppelingen; it is off by default. When it is on, OpenCash books each past day of Mollie payments whose accounts come from a rule kept with Onthouden, each payout's costs and each Mollie invoice's btw itself. Such an entry shows "OpenCash automatisch" with the rule and who turned it on. A proposal on only the last choice, one that is not complete, or one the books refuse stays in Te verwerken. When the penningmeester who turned it on steps down, Koppelingen and Te verwerken say that automatic booking stands still until a penningmeester turns it on again (#833).
- The stichting's bestuur records on the admin dashboard that a bezwaar against a rejection runs, with the day it came in. Nothing of the vereniging is deleted while it runs, and its banner names the day the bezwaar came in instead of a last day. Upheld, the vereniging becomes active and its bestuur gets the approval by e-mail; dismissed, the 30 days for the export count from that day (#840).
- Under Instellingen, Begroting the penningmeester plans a toevoeging and an onttrekking per reserve in each version of the begroting. The algemene reserve takes what is left, so it has no row. The budget report shows these amounts under Reserveringen, beside what the resultaatbestemming of the boekjaar booked (#859).
- `sudo opencash-bao-root [command]` makes a temporary OpenBao root token from the recovery key on OpenBao 2.6 and later, runs the command or a shell with it, and revokes it. Copy the script to `/usr/local/sbin/` on a running server (`deploy/hetzner/README.md`, "Changing a running server") (#877).
- Link a vereniging's Ponto organisation in Koppelingen with OAuth and PKCE over the client certificate, see its bank accounts, and unlink it, which ends the integration at Ponto. The vereniging pays Ponto itself (#883).
- The Te ontvangen card on the Overzicht opens the Saldibalans narrowed to the debiteuren, with their totals and a chip that clears the filter (#887).
- The Grootboek and the Saldibalans show each account's saldo of the boekjaar before beside this year's (#889).
- In the register of vaste activa, Afgeschreven opens the ledger of the cumulatieve afschrijvingen and Boekwaarde the ledger of the asset account, in the boekjaar shown (#898).
- A role holder who signs in through the vereniging's own sign-in and has no passkey can hand their own account over after signing in there again (#902).
- The Excel, CSV and PDF export of the kostenplaatsen report now carries the Reserveringen as a table of its own: in Excel its own sheet, in CSV a section after the kostenplaatsen, and in PDF a table under them. It has the same columns as the block on the page (#904).
- A bank account shows its bank's logo, recognised from the IBAN, on Bankrekeningen, Te verwerken, the Ponto page and the account picker of Uitbetalen: ING, ABN AMRO, Rabobank, bunq, Triodos, ASN Bank, SNS, RegioBank and Knab. OpenCash serves each logo itself; another bank keeps the plain bank icon (#911).
- The page of a posted entry links the account of each line to its page in the Grootboek and shows the file name of each document (#929).
- A booking made from a document starts on the date and the amount typed at upload, shows the amount of the document beside the total and says whether the lines match it; a new line proposes the amount still missing (#930).
- OpenCash reads the booked transactions of every bank account linked through Ponto into Te verwerken four times a day, and at once with "Nu verversen". Each account reads from a first day the penningmeester can change, an upload leaves the days Ponto reads alone, and Te verwerken shows Ponto's balance with its time next to the ledger. When the bank's consent ends, the Koppelingen page asks to renew it (#936).
- From two weeks before the bank's consent for Ponto ends, the overview and Bankrekeningen show a banner with "Toestemming vernieuwen", which renews the consent at Ponto in one step. The penningmeester also gets one e-mail a week before it ends. Once the consent has lapsed, the banner says reading stopped and offers the same button (#955).
- OpenCash now hears Ponto's webhooks. When a bank account is added in Ponto, a synchronization finishes or the consent is renewed, the accounts are read right away instead of at the next scheduled read. Every call is checked against Ponto's signature first (#957).
- Rapporten has Openstaande posten: who owes the vereniging and whom it owes on any date, per relatie, with the open items at the balansdatum in the toelichting of the jaarstukken (#963).
- The Mollie page now says when Mollie does not report new payments right away, and the penningmeester can try the webhook subscription again (#966).
- Relaties keeps the members, suppliers and sponsors of the vereniging. A line on a debiteuren or crediteuren account names its relatie, and each relatie shows what it still owes or is owed, with its bookings. Only the penningmeester adds, edits or erases a relatie (#973).
- A euro checking or savings account the penningmeester links through Ponto becomes a bank account of the vereniging by itself, on a free bank or savings account of the chart or a new one after the bank accounts (#982).
- Linking Ponto reads the bank accounts at once, and the Ponto page updates by itself while a read runs (#982).
- A bestuurslid uploads the vereniging's logo under Instellingen, Logo; members see it at once, and the sign-in list shows it once the OpenCash team approves it in the new "Logo's" queue (#992).

### Changed

- The nightly Congressus read asks only for the sale invoices that changed since the last read, and reads every invoice of the open boekjaren once a week; an invoice that did not change is not written again (#1054).
- A Congressus member webhook now reads only the members it names, one request each, and the full member sync runs once a night in each vereniging's own slot (#1054).
- OpenCash reads the Congressus sale invoices of each vereniging once a night at a fixed minute of its own between 01:00 and 06:00, instead of every vereniging at midnight at once (#1054).
- OpenCash asks Congressus more politely: one request at a time per vereniging, at least a quarter second apart and slower when the vereniging nears its rate limit, waiting out a rate limit or an outage with a little random delay, and a sync resumes from the page an outage stopped it at. A list of sale invoices longer than 20,000 shows as an outcome on the Congressus page of Koppelingen instead of being cut off in silence (#1054).
- Te verwerken shows the old and the new value of each part the bank changed in a booked line read through Ponto, where it named only the parts (#1105).
- The sign-in page no longer tells which verenigingen an e-mail address belongs to. An address at a domain a vereniging verified still goes straight to its own sign-in; every other address gets the same choice of "Inloggen met passkey" or "Inloggen via je vereniging", which searches the approved verenigingen with their own sign-in by name and plaats. The browser remembers the vereniging of the last sign-in, so the next one is a single click (#812).
- The lines behind a figure of the btw overview show the description of their booking, with the entry number under it (#890).
- Koppelingen is now a catalogue: each integration has a card with its status and one Koppelen button, plus its own page with its settings. Congressus connects through a dialog that asks for the API key (#909).
- You choose the boekjaar once, at the top right of the top bar, and every page shows it for the rest of the session. The 16 pages that each had a Boekjaar selector no longer do. When the boekjaar shown is not the current one, a line on every page says so and leads back, and a new booking proposes a date in the chosen boekjaar (#910).
- The register of payments to people writes the hours worked as hours and minutes (`64:10`) in its Excel, CSV and PDF exports, exactly as entered (#914).
- Connecting Mollie starts reading the payments at once from the first day of the current boekjaar, on the Mollie-saldo account when the vereniging has one. The Mollie card shows "Ingelezen vanaf <datum>", and the penningmeester can change it until something of Mollie is booked (#934).

### Removed

- The bulk invitation of Congressus members under Gebruikers en rollen is gone; the member sync brings the members in (#1074).

### Fixed

- A Congressus member with a double surname keeps its second part, and the partner name is no longer joined into the name (#1010).
- A Congressus invoice for a product without a VAT category, such as contributie, now reaches Te verwerken instead of being refused (#1015).
- Settings breadcrumbs now read from Instellingen down to the page, such as Instellingen › Koppelingen › Mollie (#1031).
- A request to Ponto that the network sends twice is processed once, and a Ponto notification signed with a newly rotated key starts a read instead of being refused (#1035).
- An amount field tidies what you type or paste: it stops at two decimals, rounds a pasted amount to whole cents, reads Dutch 12.5 as 12,50 and writes every amount in the usual format when you leave the field (#1041).
- Betalingen aan personen reads hours as you write them, so Dutch 1.000 is one thousand hours and 12.5 is twelve and a half, and text that holds no number is refused at the field (#1069).
- A search in the vereniging picker that finds nothing reads out "Geen vereniging gevonden." to a screen reader as part of the list (#1079).
- A rotated encryption key of a vereniging is in a backup within minutes, so a restore can still read its data (#1083).
- The Ponto page names the last read time once when reading stopped (#1108).
- Te verwerken sets the books against the balance Ponto reports for an account, which it never showed because OpenCash read the time of Ponto's synchronization from the wrong place (#181).
- A member invited from Congressus keeps their full name: the nobility title and the second last name, each title directly before the last name it belongs to (#858).
- A screen reader reads the error under a date field as the description of that field (#938).
- Gebruikers en rollen no longer offers Rol intrekken or Rol wijzigen where OpenCash would refuse it: not on the only penningmeester's row, and not on the penningmeester's own row. A penningmeester hands their account over to a new person (#989).
- On a phone, Reserves shows each reserve's saldo and each move's amount in full: the badges wrap under the name, and the date of a move sits under where it came from (#990).

### Security

- Account recovery takes the same steps for a known and an unknown e-mail address, so its response time no longer tells whether an address has an account (#1040).
- Every uploaded document, bank statement and XAF file is scanned for known malware before OpenCash keeps it. A file with malware is refused, and so is every upload while the scanner does not answer (#1052).
- Account recovery no longer tells whether an e-mail address has an account: an unknown address goes on to the e-mailed code like any other, and the code page names no vereniging (#999).

## [0.1.4] - 2026-12-19

### Added

- The penningmeester sets a deadline for declaraties under Instellingen > Declaraties, in days after the expense date (60 by default). A member who hands in a declaratie past it, or for an expense in a closed boekjaar, gives the reason and is never refused; the penningmeester sees "Te laat ingediend" with that reason when approving (#437).
- Someone who signs in with a passkey can link their account at the association's sign-in provider from Mijn account, and then sign in either way (#480).
- The penningmeester saves the vereniging's Congressus API key under Instellingen, Koppelingen. OpenCash checks the key with Congressus before it stores it, keeps it encrypted and never shows it again; an expired key is refused with the step to extend it. The key can be replaced or removed (#55).
- The bestuurslid who signs the vereniging up declares the authority to represent it and accepts the verwerkersovereenkomst and the gebruiksvoorwaarden in the signup. OpenCash records the version and a hash of each text, and mails both texts to that bestuurslid and the role address. The question appears once the texts are no longer a concept (#555).
- The OpenCash team approves, questions or rejects a new vereniging from the review queue, and the bestuur gets a mail of each decision. The penningmeester answers a question from the banner, and the team gets a mail when an answer arrives. A rejected vereniging reads and exports its administration for 30 days, with the reason in the banner and the mail (#556).
- A new bestuur that reaches no role holder can request the administration with a signed KvK extract naming them. Every role holder gets an e-mail and can object in OpenCash for 14 days; after that the OpenCash team approves or refuses, and an approval sends the normal invitation as penningmeester (#557).
- Every Congressus sale invoice OpenCash reads waits in Te verwerken as a booking proposal: the receivable, the btw per rate and the revenue, on Contributie or Donaties or the account the penningmeester remembers per invoice type and rate. A credit invoice books the other way round, an uncollectible one gets a proposal to write it off, and Overslaan takes invoices that were booked by hand out at once. Te verwerken warns when the receivables in the ledger differ from what Congressus still has open (#58).
- The closed financial year read in from the previous package (XAF) is deleted on or after its own date, eight years after its end, after the same notice as a financial year. The XAF of the first financial year in OpenCash goes with that year (#594).
- When nobody with a role signs in for 24 months, the penningmeester, the bestuur, the kascommissie and the role address get one notice that names the vereniging and the last sign-in; the Mollie connection ends and the Congressus sync stops, and everything else keeps working. One sign-in by a role holder starts Congressus again; the retention periods run on and nothing is deleted early (#642).
- OpenCash has short gebruiksvoorwaarden under /juridisch/gebruiksvoorwaarden, next to the verwerkersovereenkomst: the vereniging checks its own figures and files its own aangiftes, a free volunteer service promises no availability, and the rules for fair use. The signup and the site footer link to them (#675).
- With a Congressus API key, OpenCash reads the sale invoices of the open boekjaren every day, or when the penningmeester clicks Nu ophalen under Koppelingen. The koppeling shows how many invoices were read and when, says when the key has expired or the administration has no financial module, and names an invoice Congressus sent in a form OpenCash refuses (#697).
- A bank line that collects Congressus invoices by direct debit, named by invoice number or end-to-end id or as a batch of one day's direct debits, is proposed in Te verwerken and booked against the receivable with one click. A storno opens the invoice again. A line that differs from its invoices shows the difference and is booked by hand (#698).
- After connecting Mollie, the penningmeester chooses under Settings, Integrations the day OpenCash reads the Mollie balance from, and the ledger account of the Mollie balance. OpenCash proposes the first day of the current financial year, or the switch date when it is later, and asks for a reason when the penningmeester starts later. It then shows Mollie's balance at the end of the day before beside the books and books the difference once, against the account the penningmeester picks (#705).
- Te verwerken shows each day with Mollie payments as one proposal that opens to its payments, refunds and chargebacks. Each payment gets the account remembered for its payment link or website and description, or the account chosen last time. The penningmeester can change it and tick Remember, and confirms the day as one entry against the Mollie balance. A refund or chargeback books on its payment's account and btw in its own day (#706).
- The penningmeester and the bestuur invite members from the Congressus member list, by member status or saved filter, in one go (#709).
- The OpenCash team gets a mail at its own address for every new signup, with the vereniging's name, plaats, soort, KvK check and a button to it in the admin dashboard. Every OpenCash mail now follows dark mode in mail clients that support it (#722).
- The OpenCash team gets a short mail when the KvK extract of a vereniging awaiting review passes (#726).
- A bestuurslid or the penningmeester of a vereniging awaiting review can upload a digitally sealed KvK extract from the banner or the overview. OpenCash checks the KvK seal, the date, the KvK number and the rechtsvorm in memory and keeps only the result, never the file. A valid extract of a vereniging moves the signup to the front of the review; any other result shows one reason on the card and the signup goes to the normal review (#726).
- The Aanmeldingen item in the admin sidebar shows how many signups wait for review. Screen readers now hear the full sentence behind the "Alleen metadata" and "Alleen lezen" badges (#734).
- The bestuur of the stichting mails a notice from the admin dashboard to the bestuur, the penningmeester and the general address of one vereniging or of every vereniging. The admin log records who sent it and to which vereniging, never an address (#743).
- The penningmeester can take a personal-data item out of a posted entry with Gegevens verwijderen: the description, the reason, the file name or counterparty of a document, or one page of a document, with the reason why. The text becomes "[verwijderd]" and the page a blank page of its size; amounts, accounts and dates stay, and the audit log records the removal without what it held (#744).
- The full export of a boekjaar now holds every declaratie of the year, open and rejected ones too, with its decision and the docref of its receipt (`declaraties.csv`), and the register of payments to people with its payees (`ontvangers.csv`, `ontvanger-jaren.csv`, `betalingen-aan-personen.csv`, `vrijwilligersregeling.csv`) (#746).
- Te verwerken shows each Mollie settlement with its revenue, the costs Mollie withheld and what it paid out. The penningmeester books the costs against the Mollie balance in one step, on the last cost account used or Mollie-kosten (#769).
- Mark the Mollie website profile Congressus uses under Koppelingen; with a Congressus API key, its payments are proposed on Debiteuren and never booked as income (#770).
- A btw-plichtige vereniging deducts the btw on Mollie's monthly invoice in the tijdvak of the invoice, from Te verwerken. The bank line of a Mollie payout proposes the Mollie balance, and Te verwerken lists the Mollie movements OpenCash does not book until the penningmeester marks them handled (#782).
- A bank line that pays a Mollie invoice is proposed on the costs without btw, and booking it with btw asks for a reason, because the invoice's btw is deducted already (#806).
- The report Herziening btw proposes the boekjaar's deduction ratio from the ledger: the omzet with a right to deduction against all omzet, rounded up to a whole percent (Uitvoeringsbeschikking OB 1968 art. 11 and 12; besluit "Omzetbelasting, aftrek van omzetbelasting" §3.3.4.2). The penningmeester marks the accounts of exempt omzet in the chart of accounts, then confirms the proposal or sets another percentage with a reason. Onroerende zaken take the werkelijk gebruik the penningmeester enters (art. 11 lid 4) (#87).

### Changed

- The verwerkersovereenkomst and the gebruiksvoorwaarden are adopted as version 1.0. The bestuurslid who signs a vereniging up now accepts both for the vereniging, and gets them by e-mail (#114).
- The privacy statement and its balancing test are adopted as version 1.0: they now cover a takeover by a new board, say who on the team sees what, and give the retention of every log as it is built. The signup form and the takeover request state the right to object on a line of its own, and the server keeps its service logs at most a year (`deploy/hetzner/README.md`) (#115).
- The privacy statement names the stichting's postal address, says that one administrator can reach the keys only when the law obliges, that deleted data stays at most 35 days in backups, and that a demand from the police may have to stay confidential (#118).
- While the OpenCash team reviews a new association, it can invite its whole board, not only one board member. Mail about declaraties and a reopened boekjaar waits for the approval; invitations, sign-in codes and security notices still go out (#558).
- One sign-in screen for everyone: sign in with a passkey at once, or type your e-mail address and OpenCash sends you to your vereniging's sign-in, your passkey, or a choice when you have an account at two verenigingen. An unknown address is told to ask the penningmeester for an invitation. A vereniging no longer has a sign-in page of its own, and account recovery starts at /recovery (#708).
- Signing in through Congressus or another issuer no longer makes an account. A member joins through an invitation: its page offers "Inloggen met Congressus" next to the passkey, and that sign-in links the member's account at the issuer, whatever its e-mail address (#709).
- The admin dashboard has the app's sidebar layout: Verenigingen and Aanmeldingen are separate pages in the sidebar, the admin's e-mail address, role and sign-out sit in the menu at the bottom, the lists show an empty state, and a vereniging's metadata and signup are shown as cards (#721).
- The draft verwerkersovereenkomst on opencash.nl now matches what OpenCash does: a data breach notice covers accounts too, e-mail can name a description and amount, Google and Sentry are listed with their address and contact, and the owner's choices on ending the agreement and on misuse are in it. The export page lists the XAF audit file, and the privacy statement states the longer answer period of AVG art. 12 lid 3 (#742).
- A vereniging the stichting suspends now reads and exports only, shows the reason in a banner on every page, and its bestuur, penningmeester and general address get a mail with the reason when the suspension starts and when it ends (#745).
- A vereniging that left OpenCash is deleted by itself once its 30 read-only days (90 after a vereffening) have passed, unless an order to preserve its data runs. The key goes first, and the confirmation goes at once and says the backups expire within 35 days. The admin dashboard no longer has a "Verwijderen starten" step (#760).
- The bestuur gets one notice three months before a financial year, a kept document or an old XAF is deleted, saying it goes on or after a date, and a financial year stays on every page until it is deleted (#761).
- One bestuurslid sets the date the vereniging leaves OpenCash, and the bestuur and the role address get an e-mail about it; any bestuurslid can withdraw it until that day. Others only hear of a passkey change when it concerns a penningmeester's passkeys (#762).
- A sign-in through Congressus no longer moves a signup up the review queue; only a signed KvK extract that names the uploader as bestuurder does (#790).

### Removed

- A vereniging no longer has a sign-in link of its own under `/v/`. Everyone signs in on the one sign-in screen, and an invitation link works without naming the vereniging (#709).

### Fixed

- Every page now says when the vereniging leaves, and after the end date until when it is read-only, with a button to the export (#714).
- The upload button for a bank statement stays disabled while the file is being read, so a second click sends nothing twice (#792).
- Taking the description out of a booking made from a declaratie works, and takes it out of the declaratie too. Any page of a PDF can be taken out, also past the twenty pages the preview shows (#798).
- On a narrow phone the page title in the admin header shortens with an ellipsis and no longer runs under the "Alleen metadata" badge (#803).
- The Congressus buttons under Koppelingen wrap inside their card on a phone (#807).
- A redaction of a booking's description now also takes the text out of the Mollie movement and the Congressus invoice it booked, and a blanked PDF page leaves no text in the form, the tags or the metadata of the file (#810).
- A blanked PDF page also removes the files and scripts embedded in the document, and the history read in from the package before OpenCash now changes only under a new data key (#813).
- Screen readers now announce the export and KvK-extract actions in the banner as links, because they open another page (#824).
- Screen readers now announce every button that opens another page as a link, such as Nieuwe boeking, Corrigeren, Kopiëren, Beginbalans and the steps of the signup (#827).
- The banner of a vereniging that waits for review now says the bestuur can be invited, not one bestuurslid (#841).
- A field's error now goes away as soon as you change that field; the errors of the other fields stay until you submit again (#843).

### Security

- A KvK extract upload is checked within a fixed memory budget, one at a time per decode slot, and at most three times a minute per user; a CRL it names is fetched only over http or https from a public host name, without redirects and within a size cap. Every answer of Mollie and Congressus is read within a size cap too (#808).
- The key of a vereniging that left is deleted by its own service with its own OpenBao token, which the app cannot read; a preservation order waits for a deletion that runs, a vereffening recorded late still gets its 90 days of export, and Mollie and Congressus are no longer read for a suspended vereniging or one past its end date. The server needs a new OpenBao policy, token, system user and timer (`deploy/hetzner/README.md`, step 7) (#809).
- A KvK extract that uses object streams or cross-reference streams is refused before it is read, so one upload cannot make the server unpack many of them; the page text and its fonts share one fixed budget (#819).

## [0.1.3] - 2026-12-18

### Added

- A register of payments to people under Declaraties, Betalingen aan personen: the penningmeester records each payment to a member or another person with its months, kind and hours, and every full-ledger role reads a year overview per person against the vrijwilligersregeling limits of that calendar year (2024 to 2026, with their source). OpenCash warns above the monthly or yearly limit, from 80% of the yearly limit, above the hourly norm and when the limits of a year are not published, and never refuses. A vereniging that withholds payroll tax also gets the overview of uitbetalingen aan derden with the address and date of birth of the people on it. The register, the year overview and one person's year export to Excel, CSV and PDF (#101).
- A receipt can be uploaded as a HEIC photo, as an iPhone takes it; OpenCash encodes it again as a JPEG like any other photo. A photo whose pixels would need more than 200 MB of memory to read is refused, and a PDF stays byte for byte as it was uploaded (BW 2:10 lid 4, AWR art. 52 lid 5) (#105).
- The full export of a boekjaar holds `auditfile.xaf`, the boekjaar as the Belastingdienst's XML Auditfile Financieel 4.0 (ODB package 4.0.3), checked against its XSD: every account with its RGS code, the beginbalans, and every entry with its kostenplaats and subkostenplaats. A transition boekjaar across three calendar years has no XAF file, which XAF cannot name, and LEESMIJ says so (#107).
- The penningmeester can pay approved declaraties with one SEPA payment file (pain.001.001.09, as the Betaalvereniging guidelines describe it) to upload at the bank, from a bank account of the vereniging, after switching it on under Bankrekeningen. A declaratie is in one file until the penningmeester releases it, every download and release stands in the audit log, and the bank statement still closes each declaratie in Te verwerken (#131).
- The penningmeester uploads a ZIP file of camt.053 statements, such as the web download of ASN Bank. Each statement in it is read, and an entry OpenCash refuses (one with a password, an archive inside the archive, a file that is no camt.053 statement) is named in the message (#37).
- A camt.053 statement of ASN Bank, SNS or RegioBank imports with its reversals: the `YES` de Volksbank writes in the reversal indicator reads as a reversal on a de Volksbank account, and a file with several accounts is checked account by account (#38).
- A camt.053 statement of Triodos Bank imports, with its statement period in UTC, and the same file uploaded twice adds each line once (#40).
- A vereniging can sign in through its own Congressus website or another OpenID Connect issuer: the penningmeester connects it under Instellingen > Inloggen, and the vereniging's sign-in link, and every address at a mail domain the vereniging proved with a DNS TXT record, go to that issuer. A member's first sign-in makes an account without a role, and a sign-in with one factor (Congressus always sends `amr` `["pwd"]`) reaches only what a member without a role reaches (OWASP ASVS 5.0 6.8.4) (#45).
- A member who signs in through their association and has no passkey yet can add one under Mijn account > Passkeys: OpenCash first sends them to sign in again at the association (`prompt=login`, `max_age=0`), and accepts only an ID token of the same member with a sign-in time after that request (#475).
- The penningmeester can let OpenCash prefill a member's IBAN from Congressus: with the new switch under Settings > Sign-in, a member who signs in through Congressus finds their IBAN already in the declaratie form (#476).
- A member whom the association removes from Congressus, or whose Congressus account stops being active, loses every OpenCash session within 5 minutes: OpenCash keeps the refresh token of each sign-in through the issuer, encrypted, and asks the issuer about it every 4 minutes. This needs "Refresh token toestaan" on in the association's Congressus app (#477).
- The penningmeester edits the chart of accounts under Instellingen, Rekeningschema: switches an account on or off, adds one under an RGS code, renames, translates and renumbers it, and makes every account number longer. A refusal (a duplicate or malformed number, a balance in an open boekjaar, a side change of an account with bookings) shows on its field, and a first digit off the side of the RGS code asks for a confirmation. The other roles read the chart (#528).
- Instellingen, Boekjaren lists every boekjaar. The penningmeester opens the next one (twelve months, or a transition year after a statuten change), closes one, reopens a closed one with a reason the bestuur receives by e-mail, and records the date of the ALV that adopted it, after which it is final (#529).
- The penningmeester links a kostenplaats to its own kas and bank accounts from its row menu under Instellingen, Kostenplaatsen; an account that is no kas or bank account, or that another kostenplaats owns, is refused (#538).
- The penningmeester changes the kostenplaats of a bank account from its row menu under Instellingen, Bank- en kasrekeningen, or removes it (#540).
- A vereniging that switches to OpenCash reads in the XML Auditfile Financieel 4.0 of the last boekjaar it closed elsewhere, under Beginbalans. OpenCash checks the file against the XSD and the rules of the functional specification and names the line and element of a refusal. It proposes an OpenCash account per account of the file by its RGS code, or a new account under the file's number or the next free one. The penningmeester confirms the mapping and can give a commissie account a kostenplaats. The closing saldi then open the first boekjaar, with the result of that year on Resultaat boekjaar. The file stays as it came, every role can download it, and its baten and lasten are the prior-year column of the first Staat van baten en lasten (#550).
- The penningmeester of a vereniging that is or was an ondernemer for the btw, btw-plichtig or in the KOR, enters its btw-id under Instellingen, Btw en vpb. OpenCash keeps it encrypted, checks its form (NL, 9 digits, B, 2 digits), and shows it above the btw overview and on its export. The XAF file of the full export names the btw-id as `taxRegIdent` and the KvK number from the signup as `Commercenr` (#554).
- A bank line read again that may repeat a line read before shows in Te verwerken as a possible duplicate, and the penningmeester confirms it as a duplicate or keeps both lines (#564).
- Saving the btw-id under Instellingen, Btw en vpb now asks VIES. A btw-id VIES does not know is saved with a warning, and when VIES or the member state does not answer within 10 seconds the page says "VIES is niet bereikbaar". The penningmeester can also enter the omzetbelastingnummer, checked against the rules of the btw aangifte (9 digits with the elfproef, B, and a subnummer) and stored encrypted (#568).
- A board member, kascommissie member or aspirant-penningmeester who signs in through Congressus is asked for their passkey right after, and reaches the books only once it is given. A refused passkey sends the member an e-mail (#57).
- Once the OpenCash team approves a vereniging, the penningmeester's overview shows an "Aan de slag" list: check the boekjaar and beginbalans, connect Congressus, connect Mollie, upload the first bank statement and invite the other bestuursleden. Each item ticks itself when its work is done, can be skipped, and the skipped items show again from Gebruikers en rollen. The aspirant-penningmeester sees the list read-only (#585).
- The full export of the first boekjaar carries the XAF file read in from the previous package, as it came, in `vorig-pakket/`; LEESMIJ names it and MANIFEST.sha256 holds its checksum (#598).
- When a vereniging switches to OpenCash, the penningmeester can give the date each btw tijdvak before the switch was filed from the previous package. Under Instellingen, Btw en vpb such a tijdvak shows as filed elsewhere, with its date or with "Elders ingediend, datum onbekend" (#599).
- A vereniging can switch to OpenCash on any date in its boekjaar. The penningmeester uploads the XAF 4.0 auditfile of the current boekjaar up to the switch date, and optionally the one of the last boekjaar it closed elsewhere, maps the accounts, kostenplaatsen, projects and btw codes, and confirms. The lines before the switch date stay read-only history that the grootboek, the balans, the winst-en-verliesrekening, the kostenplaatsen and the btw overview read beside the bookings in OpenCash; a booking before the switch date is refused, and the btw tijdvakken that ended before it count as filed. Each file can be downloaded as it came, and the full export carries both files and the history (#599).
- The retention schedule: a boekjaar stays in OpenCash 7 years after its end, then one year in the export only, and is then deleted with its documents and bank files. The penningmeester, the bestuur and the vereniging's role address hear 3 months, 1 month and 1 week before. The reports of later boekjaren keep their figures, a later entry that still refers to the boekjaar postpones the deletion, and the stichting's bestuur records a preservation order on the admin dashboard, which stops every deletion of that vereniging while it runs (#602).
- Recurring bookings and Kopiëren: the penningmeester saves a booking form as a monthly, quarterly or yearly booking with an optional end date and counterparty IBAN. Each due booking waits in Te verwerken to be booked through the form or skipped, and a bank line of the same amount and account within 7 days is proposed as its payment; OpenCash never posts one by itself. Kopiëren on a booking opens the form filled in with its lines (#604).
- Settings, Koppelingen: the penningmeester of an approved vereniging connects its own Mollie account through Mollie Connect, and disconnects it again. OpenCash keeps Mollie's refresh token encrypted under the vereniging's key, revokes it at Mollie on disconnect and when the vereniging is deleted after leaving, and calls Mollie in test mode on every server but production (#61).
- A new vereniging signs up at /aanmelden and creates a passkey. The vereniging starts at once as pending, with the applicant as its first penningmeester, and the OpenCash team reviews it. The KvK number is checked against free.bedrijfsdata.nl; any other answer or an outage goes to the review without stopping the signup. A network starts at most a few new administrations a day. The review queue shows each signup's KvK check, city, sign-in method, e-mail domain and board role. The confirmation that a leaving vereniging's data is deleted goes to the role address given at signup (#63).
- A document that is still current outlasts its financial year. The penningmeester sets "Actueel tot" (a date or "nog lopend") on a contract, claim or debt in Documenten, and a fixed asset keeps its own documents while it is on the balance sheet. When the financial year is deleted, those entries stay with their documents and go on their own date after the same three notices. The archive shows until when each document is kept and why, and the first notice about a financial year lists the documents on a debtors or creditors account that is not at zero (#643).
- OpenCash asks a generic OpenID Connect issuer for a refresh token (`offline_access`) when the issuer lists it, so a member removed there loses their session within minutes. Instellingen > Inloggen names the Congressus step "Refresh token toestaan" and warns when the last sign-in gave no refresh token (#680).
- A register of fixed assets (Vaste activa). The penningmeester makes an asset of a booking line on an asset account or of a beginbalans line, with its kind, kostenplaats, useful life, residual value and btw. OpenCash proposes the straight-line depreciation of the boekjaar as one entry to confirm, books a disposal or sale with its gain or loss, and shows the register against the balans. Each archived document shows until when it is kept: while its asset stands, then seven years after the boekjaar it left (BW 2:10 lid 3, AWR art. 52 lid 4), and nine years after ingebruikname for real estate of a btw-ondernemer (Wet OB 1968 art. 34a). A report Herziening btw shows the yearly herziening of the btw on assets in their term (Uitvoeringsbeschikking OB 1968 art. 13 and 13a) (#87).

### Changed

- A rejected declaratie loses its receipt and IBAN by itself 12 months after the rejection, in every vereniging, every day; the decision and its reason stay. Nothing goes while the bestuur of the stichting has recorded a preservation order for the vereniging (#436).
- A passkey OpenCash no longer knows, such as one removed or reset, is refused with its own message, and the browser is told to stop offering it where it supports the WebAuthn signal methods (#534).
- Only the penningmeester adds, renames, renumbers, switches off and removes kostenplaatsen; a bestuurslid who may book still books on them and adds subkostenplaatsen (#538).
- Accepting an invitation with a passkey OpenCash no longer knows gets the same message as signing in, and the browser is told to stop offering that passkey (#545).
- A refused upload says why: a photo with too many pixels, a PDF locked with a password and a PDF that takes longer than 10 seconds to draw each get their own message, next to the ones for a file that is no PDF or photo and a file over 10 MB (#559).
- Only the penningmeester records and removes payments in the register of payments to people and changes its year setting, ages and UBD details; the bestuur, the kascommissie and the aspirant-penningmeester read it (#569).
- A vereniging that answers "btw-plichtig" at signup starts with the btw status btw-plichtig from its first boekjaar, which the penningmeester can change under Instellingen. The page for a KvK number that OpenCash already holds now tells a new bestuur without access to e-mail support (#573).
- The signup at /aanmelden is a wizard of three steps with a progress bar and a side panel: find the vereniging by its KvK number (or continue without one), describe the vereniging (name filled from the KvK source, kind, city, start of the boekjaar, whether it is btw-plichtig, and the board's address), and create the account with the e-mailed code and a passkey. A KvK number that already has an administration shows that the vereniging uses OpenCash already and creates nothing. The review queue shows the kind and the btw answer (#573).
- The privacy statement, the balancing test and the verwerkersovereenkomst now say that OpenCash processes the accounts, invitations and e-mail to users on the vereniging's behalf, as processor, and that the vereniging decides whether it processes special categories of personal data and carries its own ground of GDPR article 9. The stichting stays controller only for the review of signups, security logs, error reports and e-mail about signups and help (#606).
- The SEPA payment file now uses the pain.001 version the bank of the paying account describes (pain.001.001.09 for ABN AMRO, ING and de Volksbank, pain.001.001.03 for Rabobank), is the default for those accounts, and is not offered for a bank without a published description; the switch under Bankrekeningen is gone. The bestuur, the aspirant-penningmeester and the kascommissie can now see Uitbetalen and download payment files (#660).
- Every e-mail about something in OpenCash has a button to it, and the e-mail about a submitted declaratie shows its amount (#661).
- The web server keeps an access log again, deleted after 14 days, and the privacy statement says so (#662).
- Signing up no longer asks whether membership reveals a faith, political opinion or trade-union membership, and invitations never wait for a ground of GDPR article 9: whether a vereniging processes such data, and on which ground, is its own responsibility as controller (#667).
- With the IBAN prefill on, the declaratie form also fills in the member's name as the account holder, and the member's own IBAN from Congressus no longer raises the "nieuw IBAN" warning. The switch shows the Congressus setting it needs (#679).
- A board member, kascommissie member or aspirant-penningmeester who signs in through the issuer with one factor keeps the member pages. Opening a page of their role now sends them to give their passkey, or to add one with a link back to their declaraties, instead of showing a refusal (#681).
- The web server's access log leaves out what follows the question mark in a link, so a signed invitation link or a sign-in code never lands in it (#682).

### Fixed

- Two bank lines without a bank reference that differ only in their payment text keep their place when a bank lists them in another order, so uploading the same statement again never adds either line twice, also for lines imported before (#564).
- Booking from a document that was booked in the meantime now shows "Dit document is al gekoppeld." beside the form and keeps what you typed, instead of an error page. A booking whose receipt is refused posts nothing (#570).
- The Overboeking and Memoriaal tabs of Nieuwe boeking take a receipt, optional as on Geld uit and Geld in (#579).
- Adding a document to a posted entry when another entry took it in the meantime shows "Dit document is al gekoppeld." in the dialog instead of an error page (#582).
- A slow upload no longer keeps other requests waiting: OpenCash reads uploaded files before a request takes its database connection (#634).
- When the server is busy reading other uploads, an upload waits at most 10 seconds and is then refused with a message to try again, and the form keeps what you entered (#652).
- Admin sign-in works for a member of an admin group again: OpenCash asks Google whether the account is a member of each admin group, says when Google could not answer, and logs Google's status, reason and message without the e-mail address (#689).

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

[Unreleased]: https://github.com/OpenHospi/OpenCash/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/OpenHospi/OpenCash/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/OpenHospi/OpenCash/compare/v0.3.2...v0.4.0
[0.3.2]: https://github.com/OpenHospi/OpenCash/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/OpenHospi/OpenCash/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/OpenHospi/OpenCash/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/OpenHospi/OpenCash/compare/v0.1.5...v0.2.0
[0.1.5]: https://github.com/OpenHospi/OpenCash/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/OpenHospi/OpenCash/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/OpenHospi/OpenCash/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/OpenHospi/OpenCash/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/OpenHospi/OpenCash/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/OpenHospi/OpenCash/releases/tag/v0.1.0
