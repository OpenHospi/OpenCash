<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Security and privacy

In plain words: what OpenCash does to keep your association's books safe, and what you arrange yourselves. The technical details are in the [architecture](/docs/ARCHITECTURE).

## Where is our data? {#hosting}

- OpenCash runs at Hetzner in Falkenstein, Germany: the app, the database and your documents on one server, the keys on a server of their own beside it.
- The backups are kept encrypted at Hetzner in Nuremberg, Germany.
- Mail from OpenCash goes through Google Workspace.
- Error reports go to Sentry in the EU, without amounts or personal data.

Details: [Stack and hosting](/docs/ARCHITECTURE#_2-stack-and-hosting).

## What is encrypted? {#encryption}

- Each association has its own key. Names, IBANs, descriptions, documents and bank files are encrypted with it (AES-256).
- Amounts and dates are not encrypted, so the database can check that every entry balances.
- Every uploaded file is checked for malware.

Details: [Encrypted and Keys](/docs/ARCHITECTURE#_4-1-the-admin-never-reads-a-vereniging-s-books).

## Can the OpenCash team read along? {#team-access}

- No. Your association's key sits on a separate server. The app can use it, OpenCash's admin screen cannot.
- The admin screen shows only data about your account, such as the association's name, its status and the number of entries.
- Only the stichting's administrator has access to the key server. Every use of a key is logged, and unusual use raises an alert.
- There is no support access. When you need help, share your own screen.
- OpenCash is not a zero-knowledge service: the app opens your data to show and process it, also while nobody is signed in.

Details: [The admin never reads a vereniging's books](/docs/ARCHITECTURE#_4-1-the-admin-never-reads-a-vereniging-s-books) and [OpenBao](/docs/operations/openbao).

## How do you sign in? {#sign-in}

- There are no passwords. You sign in with a passkey or through your association's sign-in.
- A role with access to the whole bookkeeping always asks for a second step: a passkey, or your association's sign-in with two-step verification.
- After 30 minutes without activity you are signed out, and always after 8 hours.
- When someone signs in from a new browser, they get an e-mail.

Details: [Sign-in](/docs/ARCHITECTURE#_4-4-sign-in).

## Who in the association sees what? {#roles}

- The board, the treasurer-elect and the audit committee (kascommissie) read the whole bookkeeping. The treasurer-elect and the kascommissie change nothing.
- The treasurer books, and so does a board member for whom the treasurer turns on [May book](./users-and-roles.md#may-book).
- A member sees only their own expense claims.
- Only the treasurer changes or ends a [role](./users-and-roles.md).

Details: [Roles](/docs/ARCHITECTURE#_4-5-kostenplaatsen).

## Are there backups? {#backups}

- Every night OpenCash makes an encrypted backup. It is kept for 35 days at Hetzner in Nuremberg.
- Every month OpenCash restores the newest backup as a test.

Details: [Backups](/docs/ARCHITECTURE#_4-11-retention-leaving-and-export).

## Is it recorded who does what? {#audit-log}

- Every entry and every change of roles goes into a log.
- Nobody can change or delete a record in it through OpenCash.

Details: [Audit log](/docs/ARCHITECTURE#_4-1-the-admin-never-reads-a-vereniging-s-books).

## What if we leave? {#leaving}

- A board member sets an end date under [Export and leaving](./export-and-leaving.md). Until that day everything works.
- After it you can read and download everything for 30 more days.
- Then OpenCash deletes your data, the key first. The backups expire within 35 days.
- An order from the justice authorities can delay the deletion: while it runs, OpenCash deletes nothing.

Details: [Retention, leaving and export](/docs/ARCHITECTURE#_4-11-retention-leaving-and-export) and [Demands from justice](/docs/ARCHITECTURE#_4-14-demands-from-justice).

## How is the connection secured? {#connection}

- Traffic between your browser and OpenCash is encrypted with TLS 1.3, with a key exchange that also holds against future quantum computers (X25519MLKEM768).
- After every update and every day, OpenCash checks that opencash.nl and app.opencash.nl use that key exchange.

Details: [Post-quantum](/docs/ARCHITECTURE#_4-2-post-quantum).

## What you arrange yourselves

The association is responsible for the personal data in its books; Stichting OpenHospi processes it on your behalf. That is why a board member accepts the [processing agreement](https://opencash.nl/juridisch/verwerkersovereenkomst) (in Dutch) at signup.

For your own privacy records there are Dutch models: a [DPIA](https://opencash.nl/juridisch/model-dpia), a [paragraph about OpenCash for your privacy statement](https://opencash.nl/juridisch/model-privacyverklaring) and a [record of processing](https://opencash.nl/juridisch/model-register).

The treasurer takes personal data that does not belong in an entry out with [Remove personal data](./booking.md#remove-personal-data). A relation who is no longer a member you erase with [Erase personal data](./relations.md#erase-personal-data).

## Read more or report something

- The [privacy statement](https://opencash.nl/juridisch/privacyverklaring) says what data OpenCash keeps about you and for how long.
- Report a security problem to security@opencash.nl (see [Report a vulnerability](https://opencash.nl/juridisch/kwetsbaarheid-melden)).
- Report an accessibility problem to support@opencash.nl.
