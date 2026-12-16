<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Contributing to OpenCash

OpenCash is free bookkeeping software for Dutch associations (verenigingen),
mainly study and student associations: a Rust server on Laravel for Rust, with an Inertia,
React and TypeScript frontend and PostgreSQL. It is in its requirements
phase, so most work today is research, design and the foundations. Read the
[README](README.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) first.

## Contributor License Agreement

Before a pull request can be merged, its author signs the
[OpenCash Contributor License Agreement](CLA.md). You keep the copyright in
your work; the CLA grants OpenHospi a licence broad enough to offer OpenCash
under other terms besides the AGPL, and OpenHospi promises in return that
every version with your contribution stays available under the AGPL or
another OSI-approved licence.

- **As an individual:** sign Part A once. On your first pull request, the
  CLA Assistant bot (<https://cla-assistant.io/OpenHospi/OpenCash>) posts a
  comment with a link; open it, sign in with GitHub and accept the
  agreement. The `license/cla` status on the pull request turns green, and
  the signature covers every later pull request.
- **For an organisation:** if your employer or another organisation owns what
  you write, that organisation signs Part B and lists you on Schedule A.
  Contact the maintainer ([MAINTAINERS.md](MAINTAINERS.md)) to arrange it
  before you open the pull request.

A pull request whose author has not signed is not reviewed further.

## Find or file an issue first

Every change traces to an issue. Pick one from the
[open issues](https://github.com/OpenHospi/OpenCash/issues), or file one
through the [issue chooser](https://github.com/OpenHospi/OpenCash/issues/new/choose)
and wait for triage before a large change. A pull request names its issue
with `Closes #<n>`; a change no issue tracks carries the `no-issue` label.

## Build and test

You need the Rust toolchain `rust-toolchain.toml` pins (rustup installs it
for you), Node.js at the version in `.node-version`, PostgreSQL and
OpenBao. The quick start is in the [README](README.md#quick-start). The
feature tests create a database per test, so the `opencash` role needs
`CREATEDB` on your local server, once:

```sh
psql -U postgres -f database/roles.sql -c "ALTER ROLE opencash CREATEDB"
```

Before the first release, a pull request may rewrite a migration in place;
rebuild your local database with `laravel migrate:fresh` after you pull one.

Run the gate before you open a pull request:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                  # the feature tests need the PostgreSQL in DATABASE_URL
cargo deny check            # advisories, licences, bans and sources (deny.toml)
npm ci
npm run check               # Vite Plus: lint and format
npm run types:check
npm run build
```

A change under `.github/` or to a shell script also passes the repository
tooling:

```sh
zizmor --min-severity=low .github/
actionlint
shellcheck --severity=style <the shell files you touched>
bash scripts/checks/licence-headers.sh
bash scripts/checks/post-quantum.sh
bash scripts/release/changelog.sh --check
reuse lint
```

## Sources are the authority

Every bookkeeping, fiscal or legal rule cites its source: Burgerlijk Wetboek
Boek 2, the Algemene wet inzake rijksbelastingen, Belastingdienst guidance,
and the specifications vendored under `docs/specs/` and pinned in
[docs/VERSIONS.md](docs/VERSIONS.md). Cite the article or section in the pull
request and next to the code. Where no source governs a choice, say so: "no
specification governs this: our own design".

## Post-quantum

Every key exchange and signature OpenCash relies on must stay safe against a
quantum adversary: ML-KEM (FIPS 203) or a hybrid with it for key exchange,
ML-DSA (FIPS 204) or SLH-DSA (FIPS 205) or a hybrid with them for
signatures. `scripts/checks/post-quantum.sh` refuses a classical-only
primitive in first-party code or as a direct dependency, unless the line
carries `pq-exempt: <reason>` and a maintainer accepts the reason.

## Licence headers

Every hand-written file starts with an SPDX header. For a new file of your
own:

```rust
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only
```

Use the comment syntax of the file (`#` for shell, TOML and YAML; `<!-- -->`
for Markdown and HTML; `/* */` for CSS). A file adapted from the Laravel for
Rust skeleton keeps `Laravel Holdings Inc.` as a holder and the expression
`AGPL-3.0-only AND MIT`; [NOTICE](NOTICE) lists the upstreams. Files that
cannot carry a comment (JSON, lockfiles, images) are covered by
[REUSE.toml](REUSE.toml). `scripts/checks/licence-headers.sh` and `reuse lint`
check both.

## Branches and commits

- Branch names use Conventional Commits types: `feat/<slug>`, `fix/<slug>`,
  `chore/<slug>`, `docs/<slug>`, `refactor/<slug>`, `perf/<slug>`,
  `test/<slug>`, `ci/<slug>`, `build/<slug>`, `release/<slug>`.
- The pull-request title is a Conventional Commits header; the merge queue
  squashes the pull request into one commit with that title.
- Every commit is signed.
- Commit messages describe the change only: no tool attribution, no
  generated-with lines and no co-author trailers for tools.

## Changelog

A change a user sees adds a fragment under `changelog.d/`
([changelog.d/README.md](changelog.d/README.md)); a change with no such
effect carries the `no-changelog` label. Nobody edits `CHANGELOG.md` in a
feature pull request.

## No secrets and no real data

Never commit an API key, password, IBAN, member list or real financial
record. Fixtures use invented data, and every key a test needs is generated
when it runs.

## Code of conduct

Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md).
