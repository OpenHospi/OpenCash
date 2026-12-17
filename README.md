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

OpenCash is bookkeeping software for Dutch associations (verenigingen). A
treasurer keeps the association's books in it: a double-entry ledger, the
budget of each cost centre (kostenplaats) such as a committee, the members who pay contributions, and
the bank account the money moves through. At the end of the year the books
give the statements the general meeting (ALV) approves.

OpenCash is **free, forever**. There are no subscriptions and no paid
tiers, now or later; the project is financed by donations
([Support OpenCash](#support-opencash)). It is open source under the MIT License,
and it will be hosted in the EU, at Hetzner, as
[opencash.nl](https://opencash.nl).

### Who it is for

- **Study and student associations** (studieverenigingen and
  studentenverenigingen) first: associations with a board, a treasurer and
  committees that each spend their own budget.
- **Other Dutch associations** of the same shape, with or without KvK
  registration.

OpenCash is not for foundations (stichtingen), companies (BV, NV) or the
self-employed (ZZP). It is built for one legal form.

## Status

**OpenCash is in its requirements phase.** Nothing runs in production, and
there is no release. What exists today:

- the [architecture](docs/ARCHITECTURE.md) (a concept, in Dutch), with the
  owner's decisions and the open questions;
- the pinned and vendored sources every rule will cite
  ([docs/VERSIONS.md](docs/VERSIONS.md));
- the application skeleton from `laravel new opencash --rust`, with CI,
  code scanning and the repository guards.

The framework, Laravel for Rust, is beta (0.x): its APIs may break before
1.0, so its version is pinned and every upgrade is planned.

## What it will do

Everything below is **planned**, not built.

- **Bookkeeping:** a double-entry ledger with journals, periods and year-end
  closing, and the reports a general meeting approves.
- **Committees and budgets:** each committee is a cost centre in the one
  ledger, with a budget per financial year. A committee treasurer sees the
  committee's own budget and postings and submits expense claims
  (declaraties); the association's treasurer approves, pays and books every
  claim.
- **Payments:** payment links and incoming payments through Mollie.
- **Members:** member and contribution data from Congressus, the member
  administration many study associations use.
- **Bank:** the treasurer uploads the bank's statement file (camt.053, or
  MT940 where a bank offers no camt.053), and each line waits in a
  to-process list until it is booked. A PSD2 connection follows later.
- **Onboarding:** an association starts at once; invitations and
  integrations open after a review by the OpenCash team, with a KvK check
  when the association is registered.
- **Sign-in:** type your e-mail address and go to your association's own
  identity provider (Congressus, Microsoft Entra, Google Workspace or any
  OpenID Connect issuer), or sign in with a passkey. No passwords.
- **Post-quantum security:** TLS 1.3 with the hybrid X25519MLKEM768 key
  exchange, and AES-256-GCM at rest.
- **Privacy from the operator:** each association's books are encrypted
  with its own keys, and the operator's admin dashboard sees metadata only;
  it cannot read a ledger.
- **Rules as code:** VAT and corporate-tax rules from the Belastingdienst's
  published sources, versioned per year, each rule citing its source.

## Quick start

For development. You need [rustup](https://rustup.rs/) (it installs the
toolchain `rust-toolchain.toml` pins), Node.js at the version in
`.node-version`, a local PostgreSQL, and [OpenBao](https://openbao.org/)
(2.7, which wraps each vereniging's data key).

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
cargo run -- migrate --database migrations   # as opencash_owner: the database DATABASE_URL names, and its tables
npm run dev                  # the server, a queue worker and Vite together
```

Then open <http://127.0.0.1:8000>. With the Laravel CLI installed,
`laravel migrate --database migrations` and `laravel dev` do the same.

Run the checks CI runs before you open a pull request:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                   # the feature tests need the PostgreSQL in DATABASE_URL and the OpenBao in OPENBAO_ADDR
npm run check && npm run types:check && npm run build
```

[CONTRIBUTING.md](CONTRIBUTING.md) lists the rest of the gate.

## Stack

| Part | Choice | Pinned in |
|---|---|---|
| Server | Rust 1.100.1, edition 2024 | [`rust-toolchain.toml`](rust-toolchain.toml) |
| Framework | Laravel for Rust (`laravel-rust` 0.4, beta) on Axum and Tokio | [`Cargo.toml`](Cargo.toml), [`Cargo.lock`](Cargo.lock) |
| Frontend | Inertia 3, React 19.3, TypeScript 7.0, Tailwind CSS 4.3 | [`package.json`](package.json), [`package-lock.json`](package-lock.json) |
| Build | Vite Plus 1.10 (`vp check`, `vp build`) | [`package.json`](package.json) |
| Database | PostgreSQL (18 in CI, over verified TLS 1.3) | [`.github/actions/postgres-tls/action.yml`](.github/actions/postgres-tls/action.yml) |
| Key service | OpenBao 2.7.3 (Transit), on the app's server until the pilot ends | [`.github/actions/openbao/action.yml`](.github/actions/openbao/action.yml) |
| Hosting | Hetzner Cloud, EU | [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) |

## Specifications

Every rule OpenCash implements cites a pinned source: the Dutch laws and
Belastingdienst guidance, the Nederlandse Taxonomie and RGS, EU law, the
security and cryptography standards (OWASP ASVS, NIST FIPS 203 to 205, the
TLS and OAuth RFCs, OpenID Connect), and the integration APIs.
[docs/VERSIONS.md](docs/VERSIONS.md) pins each one, and `docs/specs/` holds
the vendored copies with their provenance. CI checks that every copy still
matches its pin.

## Documentation

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): the architecture and the
  decisions so far (Dutch).
- [docs/VERSIONS.md](docs/VERSIONS.md): every pinned version and source.
- [CHANGELOG.md](CHANGELOG.md): what changed, once there are releases.
- [assets/brand/](assets/brand/README.md): the brand, version 0.

## Accessibility

OpenCash aims for WCAG 2.2 AA. [ACCESSIBILITY.md](ACCESSIBILITY.md) says what
that covers, what has been tested and how to report a barrier.

## Security

Report a vulnerability privately, as [SECURITY.md](SECURITY.md) describes.
Never open a public issue for one.

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md): every
change starts from an issue, and every commit carries a `Signed-off-by:`
line under the [Developer Certificate of Origin](DCO) (`git commit -s`). Everyone follows the [Code of Conduct](CODE_OF_CONDUCT.md).

## Support OpenCash

OpenCash is free for every association and is funded by donations.
Donations will come in through Open Collective; this section links the
page once it exists.

## Licence

OpenCash is licensed under the MIT License ([LICENSE](LICENSE), `MIT`).
Copyright OpenHospi.

The application was generated from the Laravel for Rust skeleton, MIT,
Copyright (c) Laravel Holdings Inc.; [NOTICE](NOTICE) carries its notice and
those of the other upstreams, and [REUSE.toml](REUSE.toml) records the
licence of every file.
