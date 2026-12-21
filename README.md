<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/opencash-lockup-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/opencash-lockup-light.svg">
  <img src="assets/brand/opencash-lockup-light.svg" alt="OpenCash" width="290">
</picture>

**Free, open-source bookkeeping for Dutch associations: double-entry books, committees with their own budgets, and the bank and payment links a treasurer needs, hosted in the EU.**

[opencash.nl](https://opencash.nl) ·
[Docs](https://docs.opencash.nl) ·
[Quick start](#quick-start) ·
[Architecture](docs/ARCHITECTURE.md) ·
[Versions](docs/VERSIONS.md) ·
[Roadmap](https://github.com/OpenHospi/OpenCash/milestones) ·
[Contributing](CONTRIBUTING.md) ·
[Accessibility](ACCESSIBILITY.md)

**Project**<br>
[![CI](https://img.shields.io/github/actions/workflow/status/OpenHospi/OpenCash/ci.yml?branch=main&logo=githubactions&logoColor=white&label=CI)](https://github.com/OpenHospi/OpenCash/actions/workflows/ci.yml)
[![CodeQL](https://img.shields.io/github/actions/workflow/status/OpenHospi/OpenCash/codeql.yml?branch=main&logo=github&label=CodeQL)](https://github.com/OpenHospi/OpenCash/actions/workflows/codeql.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue?logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0ibm9uZSIgc3Ryb2tlPSIjZmZmIiBzdHJva2Utd2lkdGg9IjIiIHN0cm9rZS1saW5lY2FwPSJyb3VuZCIgc3Ryb2tlLWxpbmVqb2luPSJyb3VuZCIgZD0iTTEyIDN2MThNNyAyMWgxME00IDdoMTZNNCA3TDEgMTRhMyAzIDAgMCAwIDYgMFpNMjAgN2wtMyA3YTMgMyAwIDAgMCA2IDBaIi8%2BPC9zdmc%2B)](LICENSE)
[![Last commit](https://img.shields.io/github/last-commit/OpenHospi/OpenCash?logo=github&label=last%20commit)](https://github.com/OpenHospi/OpenCash/commits/main)
[![Open issues](https://img.shields.io/github/issues/OpenHospi/OpenCash?logo=github&label=issues)](https://github.com/OpenHospi/OpenCash/issues)

**Quality and security**<br>
[![OpenSSF Scorecard](https://img.shields.io/ossf-scorecard/github.com/OpenHospi/OpenCash?label=openssf%20scorecard&logo=data%3Aimage%2Fsvg%2Bxml%3Bbase64%2CPHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI%2BPHBhdGggZmlsbD0ibm9uZSIgc3Ryb2tlPSIjZmZmIiBzdHJva2Utd2lkdGg9IjIiIHN0cm9rZS1saW5lY2FwPSJyb3VuZCIgc3Ryb2tlLWxpbmVqb2luPSJyb3VuZCIgZD0iTTEyIDJsOCAzdjZjMCA1LTMuNSA5LjUtOCAxMS00LjUtMS41LTgtNi04LTExVjVaTTguNSAxMmwyLjUgMi41IDQuNS01Ii8%2BPC9zdmc%2B)](https://scorecard.dev/viewer/?uri=github.com/OpenHospi/OpenCash)
[![REUSE compliant](https://img.shields.io/badge/REUSE-compliant-green)](REUSE.toml)
[![Security policy](https://img.shields.io/badge/security-policy-brightgreen?logo=github)](SECURITY.md)

<sub>Self-tested and self-assessed; none is a certification.</sub><br>
**Compliance**<br>
[![Post-quantum: required, CI-guarded](https://img.shields.io/badge/post--quantum-required%2C%20CI--guarded-1838F0)](scripts/checks/post-quantum.sh)

**Specifications**<br>
[![OWASP ASVS 5.0.0](https://img.shields.io/badge/OWASP%20ASVS-5.0.0-000000?logo=owasp&logoColor=white)](docs/VERSIONS.md#security-identity-and-cryptography)
[![NIST FIPS 203 ML-KEM](https://img.shields.io/badge/FIPS%20203-ML--KEM-1838F0)](docs/VERSIONS.md#security-identity-and-cryptography)
[![NIST FIPS 204 ML-DSA](https://img.shields.io/badge/FIPS%20204-ML--DSA-1838F0)](docs/VERSIONS.md#security-identity-and-cryptography)
[![RFC 10024 X25519MLKEM768](https://img.shields.io/badge/RFC%2010024-X25519MLKEM768-1838F0)](docs/VERSIONS.md#security-identity-and-cryptography)
[![OpenID Connect Core 1.0](https://img.shields.io/badge/OpenID%20Connect%20Core-1.0%20errata%202-F78C40?logo=openid&logoColor=white)](docs/VERSIONS.md#security-identity-and-cryptography)
[![Nederlandse Taxonomie NT21](https://img.shields.io/badge/Nederlandse%20Taxonomie-NT21-154273)](docs/VERSIONS.md#dutch-fiscal-and-legal-sources)
[![RGS 3.9](https://img.shields.io/badge/RGS-3.9-154273)](docs/VERSIONS.md#dutch-fiscal-and-legal-sources)
[![NextGenPSD2 1.3.16](https://img.shields.io/badge/NextGenPSD2-1.3.16-0E7C86)](docs/VERSIONS.md#integrations)
[![Mollie API v2](https://img.shields.io/badge/Mollie%20API-v2-000000)](docs/VERSIONS.md#integrations)
[![Congressus API v30](https://img.shields.io/badge/Congressus%20API-v30-0E7C86)](docs/VERSIONS.md#integrations)

**Stack**<br>
[![Rust 1.100](https://img.shields.io/badge/Rust-1.100-000000?logo=rust&logoColor=white)](rust-toolchain.toml)
[![Laravel for Rust 0.4 beta](https://img.shields.io/badge/Laravel%20for%20Rust-0.4%20beta-FF2D20?logo=laravel&logoColor=white)](Cargo.toml)
[![Inertia 3](https://img.shields.io/badge/Inertia-3-9553E9?logo=inertia&logoColor=white)](package.json)
[![React 19.3](https://img.shields.io/badge/React-19.3-61DAFB?logo=react&logoColor=black)](package.json)
[![TypeScript 7.0](https://img.shields.io/badge/TypeScript-7.0-3178C6?logo=typescript&logoColor=white)](tsconfig.json)
[![Tailwind CSS 4.3](https://img.shields.io/badge/Tailwind%20CSS-4.3-06B6D4?logo=tailwindcss&logoColor=white)](resources/css/app.css)
[![Vite Plus 1.10](https://img.shields.io/badge/Vite%20Plus-1.10-646CFF?logo=vite&logoColor=white)](vite.config.ts)
[![Node.js 26.15.0](https://img.shields.io/badge/Node.js-26.15.0-5FA04E?logo=nodedotjs&logoColor=white)](.node-version)
[![PostgreSQL 18](https://img.shields.io/badge/PostgreSQL-18-4169E1?logo=postgresql&logoColor=white)](.github/actions/postgres-tls/action.yml)

</div>

## What OpenCash is

OpenCash is bookkeeping software for Dutch associations (verenigingen),
mainly study and student associations. The treasurer (penningmeester)
keeps the books in it: a double-entry ledger, a budget per cost centre
(kostenplaats) such as a committee, the members, and the bank account the
money moves through. At year end it produces the statements the general
meeting (ALV) approves.

OpenCash is free forever, financed by donations: no subscriptions and no
paid tiers. It is open source under the MIT License and runs at
[opencash.nl](https://opencash.nl), hosted at Hetzner in the EU.

It serves Dutch verenigingen only, with or without KvK registration. It is
not for foundations (stichtingen), companies (BV, NV) or the self-employed
(ZZP).

## Status

Releases v0.1.0 to v0.1.5 are out and deployed to opencash.nl. Signups stay
closed until the [v0.2.0 and v0.3.0 milestones](https://github.com/OpenHospi/OpenCash/milestones)
are done; then OpenCash opens for every vereniging at once.
[CHANGELOG.md](CHANGELOG.md) lists what each release added. Built so far:

- **Bookkeeping:** a double-entry ledger on an RGS chart of accounts,
  kostenplaatsen with budgets, declaraties (expense claims), the btw
  overview, and the jaarstukken with the year-end checklist.
- **Bank:** camt.053 statement upload, and PSD2 through Ponto Connect; each
  line waits in Te verwerken until it is booked.
- **Integrations:** Mollie for the vereniging's own payments, Congressus
  for members, invoices and sign-in, e-invoices over Peppol through the
  vereniging's own Recommand team, and an XAF import to switch from another
  package.
- **Sign-in:** type your e-mail address and go to your vereniging's own
  OpenID Connect issuer (Congressus, Microsoft Entra, Google Workspace or
  any other), or use a passkey. No passwords.
- **Privacy from the operator:** each vereniging's books are encrypted
  under its own key in OpenBao, and the admin dashboard sees metadata only.
- **Post-quantum TLS:** TLS 1.3 with the hybrid X25519MLKEM768 key
  exchange, and AES-256-GCM at rest.
- **MCP server:** AI assistants reach a vereniging's books over OAuth 2.1,
  within the user's role, once the penningmeester turns it on.

The framework, Laravel for Rust, is beta (0.x), so its version is pinned
and every upgrade is its own pull request.

## Quick start

For development. You need [rustup](https://rustup.rs/) (it installs the
toolchain `rust-toolchain.toml` pins), Node.js at the version in
`.node-version`, a local PostgreSQL, [OpenBao](https://openbao.org/) 2.7,
and ClamAV for uploads (`CLAMD_SOCKET` in `.env.example`).

```sh
git clone https://github.com/OpenHospi/OpenCash.git
cd OpenCash
npm ci                       # the frontend dependencies, from package-lock.json
cargo run -- key:generate    # writes your local environment file from .env.example, with a fresh APP_KEY
scripts/dev/postgres-tls.sh  # a development CA and certificate in storage/certs/postgres
# add the line it prints to postgresql.conf (`psql -U postgres -c 'SHOW config_file'`), restart PostgreSQL
psql -U postgres -f database/roles.sql -c "ALTER ROLE opencash_owner CREATEDB"   # once per PostgreSQL server
bao server -dev &            # in-memory OpenBao; put its address and root token in OPENBAO_ADDR and OPENBAO_TOKEN
bao secrets enable transit   # with BAO_ADDR and BAO_TOKEN set to the same
bao secrets enable -path=audit-anchors -version=1 kv   # where the audit chains are anchored
bao policy write opencash-admin deploy/hetzner/openbao/root/etc/opencash/openbao/opencash-admin.hcl
bao token create -policy=opencash-admin -no-default-policy -orphan -period=768h -field=token   # into OPENBAO_ADMIN_TOKEN
cargo run -- migrate --database migrations   # as opencash_owner: the database DATABASE_URL names, and its tables
npm run dev                  # the server, a queue worker and Vite together
```

Then open <http://127.0.0.1:8000>. With the Laravel CLI installed,
`laravel migrate --database migrations` and `laravel dev` do the same.
[CONTRIBUTING.md](CONTRIBUTING.md) has the checks to run before a pull
request.

## Stack

| Part | Choice | Pinned in |
|---|---|---|
| Server | Rust 1.100.1, edition 2024 | [`rust-toolchain.toml`](rust-toolchain.toml) |
| Framework | Laravel for Rust (`laravel-rust` 0.4, beta) on Axum and Tokio | [`Cargo.toml`](Cargo.toml), [`Cargo.lock`](Cargo.lock) |
| Frontend | Inertia 3, React 19.3, TypeScript 7.0, Tailwind CSS 4.3 | [`package.json`](package.json), [`package-lock.json`](package-lock.json) |
| Build | Vite Plus 1.10 (`vp check`, `vp build`) | [`package.json`](package.json) |
| Database | PostgreSQL (18 in CI, over verified TLS 1.3) | [`.github/actions/postgres-tls/action.yml`](.github/actions/postgres-tls/action.yml) |
| Key service | OpenBao 2.7.3 (Transit), on its own server, reached by the app over the private network | [`.github/actions/openbao/action.yml`](.github/actions/openbao/action.yml) |
| Hosting | Hetzner Cloud, EU | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) |

Every rule OpenCash implements cites a pinned source: Dutch law and
Belastingdienst guidance, the Nederlandse Taxonomie and RGS, the security
and cryptography standards, and the integration APIs.
[docs/VERSIONS.md](docs/VERSIONS.md) pins each one, `docs/specs/` holds the
vendored copies, and CI checks every copy against its pin.

## Documentation

- [docs.opencash.nl](https://docs.opencash.nl): the Handleiding (manual)
  and the technical pages.
- [docs/README.md](docs/README.md): the index of everything under `docs/`.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): the architecture and every
  decision so far.
- [docs/VERSIONS.md](docs/VERSIONS.md): every pinned version and source.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to build, test and send a change.
- [assets/brand/](assets/brand/README.md): the brand.

## Accessibility and security

OpenCash aims for WCAG 2.2 AA; [ACCESSIBILITY.md](ACCESSIBILITY.md) says
what is tested and how to report a barrier. Report a vulnerability
privately, as [SECURITY.md](SECURITY.md) describes, never in a public
issue.

## Contributing

Contributions are welcome. Every change starts from an issue, and every
commit carries a `Signed-off-by:` line under the
[Developer Certificate of Origin](DCO) (`git commit -s`). Read
[CONTRIBUTING.md](CONTRIBUTING.md) first. Everyone follows the
[Code of Conduct](CODE_OF_CONDUCT.md).

## Support OpenCash

OpenCash is free for every association and funded by donations through
Open Collective. This section links the page once it exists.

## Licence

OpenCash is licensed under the MIT License ([LICENSE](LICENSE)), copyright
OpenHospi. The application started from the Laravel for Rust skeleton
(MIT, Copyright (c) Laravel Holdings Inc.). [NOTICE](NOTICE) carries the
notices of every upstream, and [REUSE.toml](REUSE.toml) records the licence
of every file.
