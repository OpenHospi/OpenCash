<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Contributing to OpenCash

OpenCash is free bookkeeping software for Dutch associations (verenigingen):
a Rust server on Laravel for Rust, an Inertia, React and TypeScript
frontend, and PostgreSQL. Read the [README](README.md) and
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) first. Coding agents follow
[AGENTS.md](AGENTS.md), which holds the full working rules.

## Developer Certificate of Origin

OpenCash is licensed under the MIT License, and you keep the copyright in
your contribution. Every commit certifies the
[Developer Certificate of Origin 1.1](DCO): you wrote the change, or you have
the right to submit it under the project's licence. You certify it with a
`Signed-off-by:` line carrying the name and e-mail address of the commit's
author:

```text
Signed-off-by: Your Name <you@example.org>
```

`git commit -s` adds the line. The `dco` check fails a pull request with a
commit that lacks it; `git commit --amend -s` fixes the last commit, and
`git rebase --signoff main` fixes them all. Commits by Dependabot are
exempt.

## Find or file an issue first

Every change traces to an issue. Pick one from the
[open issues](https://github.com/OpenHospi/OpenCash/issues), or file one
through the [issue chooser](https://github.com/OpenHospi/OpenCash/issues/new/choose)
and wait for triage before a large change. A pull request names its issue
with `Closes #<n>`; a change no issue tracks carries the `no-issue` label.

## Build and test

The [README quick start](README.md#quick-start) sets up the toolchain,
PostgreSQL, OpenBao and the database. ClamAV scans every upload; point
`CLAMD_SOCKET` at your local `clamd`. The rules behind those steps:

- **PostgreSQL over TLS only.** The app checks the server
  (`sslmode=verify-full`). `scripts/dev/postgres-tls.sh` makes a development
  CA and a server certificate, and its header says how to start PostgreSQL
  with them.
- **Two database users.** The app connects as `opencash`, which owns
  nothing. `opencash_owner` runs the migrations and builds the feature
  tests' databases, so it needs `CREATEDB` once:
  `psql -U postgres -f database/roles.sql -c "ALTER ROLE opencash_owner CREATEDB"`.
  Run every migration command on the owner's connection:
  `laravel migrate --database migrations`.
- **OpenBao with Transit.** Every command, `laravel make:*` and `migrate`
  included, refuses to start without it. A dev server keeps everything in
  memory:

  ```sh
  bao server -dev &            # prints its address and root token
  export BAO_ADDR=http://127.0.0.1:8200 BAO_TOKEN=<the root token>
  bao secrets enable transit
  bao secrets enable -path=audit-anchors -version=1 kv
  bao policy write opencash-admin deploy/hetzner/openbao/root/etc/opencash/openbao/opencash-admin.hcl
  bao token create -policy=opencash-admin -no-default-policy -orphan -period=768h -field=token
  ```

  Put the same address and token in `OPENBAO_ADDR` and `OPENBAO_TOKEN`, and
  the last token in `OPENBAO_ADMIN_TOKEN`, which admin requests use.
- **`APP_ENV` and the session driver.** `.env.example` sets `APP_ENV=local`
  and `SESSION_DRIVER=database`; the app refuses the framework's default
  cookie session driver. A shell that does not load your environment file,
  such as one in a git worktree, sets both itself:
  `export APP_ENV=local SESSION_DRIVER=database`.
- **Migrations are forward only.** A migration that shipped in a release
  is never edited; a schema change is a new migration made with
  `laravel make:migration <name>`. `scripts/checks/released-migrations.sh`
  checks it. After you pull, run `laravel migrate --database migrations`.

Run the gate before you open a pull request:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
scripts/dev/with-scratch-services.sh "${TMPDIR:-/tmp}/opencash" -- cargo test
cargo deny check            # advisories, licences, bans and sources (deny.toml)
npm ci
npm run check               # Vite Plus: lint and format
npm run types:check
npm run build
bash scripts/release/changelog.sh --check
```

`scripts/dev/with-scratch-services.sh <dir> -- cargo test` runs the tests
against a fresh PostgreSQL and OpenBao of their own, as CI does, and removes
both afterwards. Every vereniging a test creates leaves a Transit key
behind, so `cargo test` refuses any other OpenBao. The browser journeys run
the same way with `-- npm run test:e2e`.

A change under `.github/` or to a shell script also passes the repository
tooling:

```sh
zizmor --config .github/zizmor.yml --min-severity=low .github/
actionlint
shellcheck --severity=style <the shell files you touched>
bash scripts/checks/licence-headers.sh
bash scripts/checks/post-quantum.sh
reuse lint
```

### Local mail

Locally the app writes each e-mail to its log (`MAIL_MAILER=log`). To see
the e-mails as they render, run the app through Mailpit
(`brew install mailpit`):

```sh
scripts/dev/mailpit.sh "${TMPDIR:-/tmp}/opencash" -- cargo run -- serve
```

The script starts Mailpit on free ports with STARTTLS on a development CA's
certificate, prints the web UI address, and runs the command with
`MAIL_MAILER=smtp`, `MAIL_HOST`, `MAIL_PORT` and `MAIL_CA_FILE` set. Without
a command it waits for Ctrl-C. Production refuses `MAIL_CA_FILE`.

### Live checks against the providers' test environments

The integration tests run against fakes. The live checks call each
provider's test environment through the same client code:

```sh
scripts/dev/live-checks.sh mollie
scripts/dev/live-checks.sh congressus
scripts/dev/live-checks.sh congressus-journey
scripts/dev/live-checks.sh ponto
scripts/dev/live-checks.sh recommand
```

They run under `with-scratch-services.sh` and read only their provider's
keys from the main checkout's environment file (`.env.example` names and
describes each key). A check whose key is missing prints `skipped:` and
makes no request. These rules keep them on synthetic data:

- **Mollie:** a key that is not a test-mode key (`test_`), or an
  organisation token that is not `access_`, stops the run before any
  request. One check pays four test payments to their final status at the
  test checkout with a headless browser (`scripts/dev/mollie-checkout.mjs`),
  so it needs `npm ci` and skips without Playwright.
- **Congressus:** the key belongs to a demo administration with synthetic
  data only. The checks add synthetic members, a group with memberships, a
  product and a sent sale invoice, and print field names, never values. The
  sign-in check also needs the demo's OpenID Connect app and a synthetic
  member (`CONGRESSUS_TEST_OIDC_*`, `CONGRESSUS_TEST_ISSUER`,
  `CONGRESSUS_TEST_MEMBER_*`); it listens on port 8766 and signs in with a
  headless browser (`scripts/dev/congressus-sign-in.mjs`) that keeps no
  trace.
- **Congressus journey:** `congressus-journey` runs
  `tests/e2e/congressus-demo.spec.ts` on port 8766 with the same keys: the
  penningmeester connects the demo as the issuer, adds the API key and
  syncs, and a synced member signs in without an invitation and hands in a
  declaratie. It takes about four minutes (the member sync waits out its
  two-minute debounce) and keeps no trace, screenshot or video.
- **Recommand:** the key is a JWT of a Recommand playground team, never a
  production team; the check sends a synthetic invoice from the team's
  company to itself.

## Sources are the authority

Every bookkeeping, fiscal or legal rule cites its source: the law, the
Belastingdienst's guidance, and the specifications vendored under
`docs/specs/` and pinned in [docs/VERSIONS.md](docs/VERSIONS.md). Cite the
article or section in the pull request and next to the code. Where no
source governs a choice, say so: "no specification governs this: our own
design".

A source whose terms forbid redistribution is cache only: the repository
holds its `PROVENANCE.md` and pin, and the bytes live in the git-ignored
`.vendor-cache/`. Fill that cache after you clone, and again after a pull
that moves a cache-only pin:

```sh
bash scripts/vendor/cached-pages.sh   # the kennisbank, FIDO CTAP, privacy guidance, processor terms, case law
git restore docs/specs                # the run restamps the Fetched date in each PROVENANCE.md
```

The other cache-only trees each have their own script under
`scripts/vendor/` (`belastingdienst.sh`, `sbr-nt.sh`, `congressus-api.sh`,
`mollie-api.sh`, `kvk.sh`, `vies.sh`, `ncsc-tls.sh`, `bank-formats.sh`,
`iban-registry.sh`); run the one whose source you need the same way.
`scripts/checks/versions.sh` checks every cache that is present against its
pin.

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
// SPDX-License-Identifier: MIT
```

Use the comment syntax of the file (`#` for shell, TOML and YAML; `<!-- -->`
for Markdown and HTML; `/* */` for CSS). A file adapted from the Laravel for
Rust skeleton keeps `Laravel Holdings Inc.` as a holder; a file adapted from
the Cadasto B.V. tooling keeps `Cadasto B.V.` and the expression
`MIT AND Apache-2.0`; [NOTICE](NOTICE) lists the upstreams. Files that
cannot carry a comment (JSON, lockfiles, images) are covered by
[REUSE.toml](REUSE.toml). `scripts/checks/licence-headers.sh` and `reuse lint`
check both.

## Branches and commits

- Branch names use the Conventional Commits types: `feat/<slug>`,
  `fix/<slug>`, `chore/<slug>`, `docs/<slug>`, `refactor/<slug>`,
  `perf/<slug>`, `test/<slug>`, `ci/<slug>`, `build/<slug>`,
  `release/<slug>`.
- The pull-request title is a Conventional Commits header; the merge queue
  squashes the pull request into one commit with that title.
- Every commit is signed and signed off.
- Commit messages describe the change only: no tool attribution, no
  generated-with lines and no co-author trailers for tools.

## Changelog

A change a user sees adds a fragment under `changelog.d/`
([changelog.d/README.md](changelog.d/README.md)); a change with no such
effect carries the `no-changelog` label. Nobody edits `CHANGELOG.md` in a
feature pull request.

## Documentation site

docs.opencash.nl is built with VitePress from `docs-site/`, which has its
own `package.json` and lockfile. The Handleiding lives in
`docs-site/handleiding/` (Dutch) and `docs-site/en/manual/` (English) and
describes only what is merged on `main`. The Technisch pages render from
their own files in the repository: the list in
`docs-site/.vitepress/config.ts` decides which are published, and
`docs/specs/` never is. The manual's screenshots come from
`npm run screenshots:manual` (`tests/e2e/manual-screenshots.spec.ts`),
light mode at 1440 px, synthetic data only; its four videos come from
`npm run videos:manual` (`tests/e2e/manual-videos.spec.ts`) the same
way. A change to a page the site renders passes its build:

```sh
cd docs-site
npm ci
npm run dev          # http://localhost:5173
npm run types:check
npm run build        # what ci.yml checks and docs.yml publishes
```

## No secrets and no real data

Never commit an API key, password, IBAN, member list or real financial
record. Fixtures use invented data, and every key a test needs is generated
when it runs.

## Code of conduct

Everyone who takes part follows the [Code of Conduct](CODE_OF_CONDUCT.md).
