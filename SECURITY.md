<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Security policy

OpenCash will hold the books of Dutch associations (verenigingen): member data,
bank transactions and payment links. It is in its requirements phase and
nothing runs in production yet, but the code on `main` is treated as if it
did.

## Supported versions

There is no release yet. Until the first release, only `main` receives
fixes. After it, only the newest release and the hosted service at
opencash.nl will; there are no maintenance branches and no backports.

## Reporting a vulnerability

**Do not open a public issue for a security vulnerability.** Report it
privately by e-mail to <security@opencash.nl>, or through
[GitHub private vulnerability reporting](https://github.com/OpenHospi/OpenCash/security/advisories/new)
("Report a vulnerability" on the repository's Security tab).

In scope: anything that lets one organisation read or change another's data,
lets the operator read an organisation's books, bypasses authentication or
authorisation, leaks a secret, or weakens the cryptography below its stated
level (a classical-only key exchange or signature where a post-quantum one is
required).

## Response times

OpenCash is maintained by one person, so these are best effort: an
acknowledgement within about 5 business days and an initial assessment within
about 10. A confirmed vulnerability is fixed on `main` (and, once there are
releases, in a new patch release) and published as a GitHub security advisory.

## Coordinated disclosure

Please give us 90 days, or until a fix is published if that is sooner, before
you disclose a vulnerability publicly. We credit reporters in the advisory
unless they ask us not to.
