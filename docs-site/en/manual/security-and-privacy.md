<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Security and privacy

In plain words: what OpenCash does to keep your association's books safe, and what you arrange yourselves.

## Who sees what

- Only people you invite or let in reach your administration. What someone sees depends on their [role](./users-and-roles.md).
- The OpenCash team sees only data about your account, such as the association's name, its status and the number of entries. The team cannot read your bookkeeping, not even to help. When you need help, share your own screen.
- Every change of roles and every entry goes into a log that nobody can alter.

## Signing in

- There are no passwords. You sign in with a passkey or through your association's sign-in.
- When someone signs in from a new browser, they get an e-mail.
- A role with access to the books always asks for a second step: a passkey, or your association's sign-in with two-step verification.

## Encryption and storage

- OpenCash runs on Hetzner servers in Germany. The backups are kept encrypted at a second Hetzner location in Germany.
- Each association has its own key. Names, IBANs, descriptions, documents and bank files are encrypted with it (AES-256). Amounts are not encrypted, so the database can check that every entry balances.
- Traffic between your browser and OpenCash is encrypted with TLS 1.3, protected against future quantum computers too.
- Every uploaded file is checked for malware.
- Error reports go to Sentry in the EU, without amounts or personal data.

## What you arrange yourselves

The association is responsible for the personal data in its books; Stichting OpenHospi processes it on your behalf. That is why a board member accepts the [processing agreement](https://opencash.nl/juridisch/verwerkersovereenkomst) (in Dutch) at signup.

For your own privacy records there are Dutch models: a [DPIA](https://opencash.nl/juridisch/model-dpia), a [paragraph about OpenCash for your privacy statement](https://opencash.nl/juridisch/model-privacyverklaring) and a [record of processing](https://opencash.nl/juridisch/model-register).

The treasurer takes personal data that does not belong in an entry out with [Remove personal data](./booking.md#remove-personal-data). A relation who is no longer a member you erase with [Erase personal data](./relations.md#erase-personal-data).

## Read more or report something

- The [privacy statement](https://opencash.nl/juridisch/privacyverklaring) says what data OpenCash keeps about you and for how long.
- Report a security problem to security@opencash.nl (see [Report a vulnerability](https://opencash.nl/juridisch/kwetsbaarheid-melden)).
- Report an accessibility problem to support@opencash.nl.
