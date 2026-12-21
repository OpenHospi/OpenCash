<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# AGENTS.md

**OpenCash** is free accounting software (boekhouding) offered as a
service at <https://opencash.nl> for Dutch **verenigingen** with commissies,
mainly studie- en studentenverenigingen ("Voor studenten, door
studenten."). It is not for stichtingen, BVs or other legal forms, never for
a ZZP'er or an eenmanszaak, and it serves the Dutch market only. The landing page and the application are one
Laravel for Rust app, hosted at Hetzner in the EU. The repository is
`OpenHospi/OpenCash`.

The requirements are a **draft that is still being gathered**, and
`docs/ARCHITECTURE.md` is concept v0 with open questions. Never invent or
complete a requirement: flag the gap and ask the owner.

This file is the working discipline for every coding agent. Claude Code
reads it through `CLAUDE.md`, which adds the Claude-specific parts (memory,
hooks, agents, skills, MCP servers). The scoped rules live in
`.claude/rules/` and the standing decisions in `.claude/memory/`; they apply
to every agent, whatever tool runs it.

## Standing decisions (owner, 2026-12-14)

One fact per file in `.claude/memory/`; `MEMORY.md` is the index.

- **Verenigingen only, Dutch market only.** Not stichtingen (their
  bookkeeping has no leden and no contributie), BVs or other legal forms;
  never ZZP or eenmanszaak. The free KvK lookup cannot tell a vereniging
  apart; the signed KvK extract a bestuurslid may upload after signup
  gives the rechtsvorm (owner, 2026-12-18). A vereniging without KvK
  registration may join too, without the KvK check.
- **Kostenplaatsen** are cost centres (dimensions) in one ledger, with a
  budget per financial year, a three-digit number, an "Actief" switch and
  optional subkostenplaatsen (sub cost centres) under any of them. No
  role or access exists per kostenplaats; a commissie is a kostenplaats
  whose "Is een commissie" flag only groups the display (owner,
  2026-12-16). Every member may submit a declaratie, and the penningmeester
  sets its account, kostenplaats and subkostenplaats. A kostenplaats may have its
  own kas or bank account, which is still an account of the vereniging
  linked to it (owner, 2026-12-15).
- **Stack:** Laravel for Rust (`laravel-rust` 0.4, beta, on Axum and Tokio),
  Inertia v3 with React 19, TypeScript and Tailwind 4, Vite Plus, npm,
  PostgreSQL. Rust and Node are pinned in `docs/VERSIONS.md`.
- **Licence:** MIT (owner, 2026-12-16), copyright holder OpenHospi.
  Contributions come in under the Developer Certificate of Origin 1.1
  (`DCO`), so every commit is signed off.
- **Sign-in starts with the e-mail address** and routes to the
  vereniging's own OIDC issuer (Congressus, Microsoft Entra, Google
  Workspace, any generic issuer), which the vereniging registers and
  configures; OpenCash runs no platform-wide Google or Microsoft login.
  Without an issuer the user signs in with a passkey (phone or security key
  as fallback). No passwords, no magic-link login (ASVS 5.0 6.3.6), no SAML.
- **The platform admin never reads a tenant's bookkeeping.** The admin
  dashboard shows metadata only, through its own role and database user.
  Tenant data is under per-tenant envelope encryption. The OpenCash
  team has no support access to a tenant's books; the penningmeester shares
  their own screen. Not zero-knowledge (owner, 2026-12-14): per-vereniging AES-256
  data keys wrapped by a self-hosted OpenBao the app can use and admins
  cannot (`docs/research/tenant-data-protection.md`).
- **Post-quantum safety is a hard requirement:** hybrid TLS key exchange
  X25519MLKEM768, AES-256-GCM at rest, ML-DSA (FIPS 204) for any signature OpenCash makes.
- **Integrations:** Mollie, Congressus, bank statements by manual upload
  first (camt.053, MT940, bank-specific profiles; PSD2 later), and a KvK
  check (the free.bedrijfsdata.nl lookup at signup, then an optional
  signed extract verified against the Dutch trusted list; no OpenKvK). The rules of the Belastingdienst and other bodies are vendored
  and turned into generated code ("rules as code").
- **Own brand identity, direction "B · Euro"** (not derived from
  OpenHospi or any other project): an open ring that reads as O,
  C and €; cobalt primary, coral accent (fill only), Plus Jakarta Sans.
  `assets/brand/tokens.css` is the source of truth for colours; never use
  OpenHospi's teal. A brand change is an owner decision.
- **Observability:** Sentry, organisation `stichting-openhospi` in the EU
  region (`de.sentry.io`). Never send ledger data, amounts tied to a person,
  or personal data to Sentry.
- **Free forever, financed by donations and sponsoring.** Never subscriptions, paid
  plans, paywalls or feature tiers; no agent designs pricing or billing.
  Mollie serves only the verenigingen's own payments, never billing of
  OpenCash customers. Donations go through Open Collective
  through a fiscal host; which one is open. A sponsor gets only its logo on the website (owner, 2026-12-21).
- **Reports only, no filing.** OpenCash produces the figures and
  overviews for BTW, VPB and the jaarrekening; it never files an aangifte
  with the Belastingdienst (no Digipoort or SBR filing integration).
- **The core first, then go-live for everyone** (owner, 2026-12-15,
  2026-12-19): v0.1.0 is the core, then v0.2.0 and v0.3.0 in build order.
  There is no pilot: OpenCash goes live for every vereniging when every
  milestone is done. Keep every design as simple as a small volunteer team
  can run.
- **Milestones and issues are the plan**; no project board.

## The specifications are the oracle

Dutch law and the rules of the Belastingdienst, SBR and the Nederlandse
Taxonomie, OWASP ASVS 5.0, the OAuth and OpenID Connect specifications,
NIST FIPS 203 and 204, the Mollie, Congressus and PSD2 API specifications,
and the documentation of the pinned `laravel-rust` crate decide behaviour.
Each is vendored under `docs/specs/` at the version `docs/VERSIONS.md`
pins (`.claude/rules/spec-adherence.md`, `.claude/rules/vendored-inputs.md`).
Another bookkeeping package is prior art, never the oracle.
`docs/ARCHITECTURE.md` records what is decided; it does not decide.

## Project layout

- `src/app.rs`: application configuration (`Application::configure()`),
  migrations, auth, routing and middleware.
- `src/routes/`: route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/`: request handlers, organised by resource.
- `src/http/middleware/`: middleware, including `HandleInertiaRequests`.
- `src/models/`: models with their factories and policies.
- `src/config/`: configuration structs.
- `src/console/`: console commands and the schedule.
- `src/events/` and `src/listeners/`: events and listeners, as the
  framework's `structure.md` places them; neither folder exists until the
  first event does.
- `database/migrations/`: migrations, compiled into the binary.
- `resources/js/pages/`: Inertia React pages.
- `tests/it/`: the Rust tests, one file per topic
  (`.claude/rules/testing.md` has the one exception).
- `docs/specs/`, `docs/VERSIONS.md`: vendored sources and the pin matrix.

## Commands

- Run tests: `scripts/dev/with-scratch-services.sh <scratch dir> -- cargo test`
  (filter by name: `-- cargo test posts`); `cargo test` refuses any OpenBao
  but the throwaway one, because the tests leave a Transit key per vereniging.
- Run app commands: `laravel <command>` (`laravel route:list`,
  `laravel list`, `laravel migrate`), or `cargo run -- <command>` when the
  `laravel` CLI is not installed.
- Lint Rust: `cargo clippy --all-targets -- -D warnings`.
- Format Rust: `cargo fmt`.
- Typecheck the frontend: `npm run types:check`.
- Lint and format the frontend: `npm run check` / `npm run check:fix`
  (`vp check`).
- Build frontend assets: `npm run build` (`npm run build:ssr` for SSR).
- Build the docs site (docs.opencash.nl): in `docs-site/`, `npm ci`, then
  `npm run types:check` and `npm run build`, as CI does.
- The local gate before a pull request: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test`,
  `npm run types:check`, `npm run check`, `npm run build`,
  `scripts/release/changelog.sh --check` (every fragment is a Markdown list
  item, as CI's guards job checks), and the docs-site
  `npm run types:check` and `npm run build` when a page it renders changed
  (`docs/`, `docs-site/`).
- Generate a migration: `scripts/dev/with-scratch-services.sh <scratch dir>
  -- laravel make:migration <name>`. The CLI boots the app, which stops at
  startup without the database URL, OpenBao and `APP_ENV` the wrapper sets.
- Run the tests and the browser journeys against fresh services of their
  own: `scripts/dev/with-scratch-services.sh <scratch dir> -- cargo test`
  (or `-- npm run test:e2e`). It
  starts a TLS PostgreSQL and a dev OpenBao on free ports, exports
  `DATABASE_URL`, `OPENBAO_ADDR`, `OPENBAO_TOKEN` and
  `OPENBAO_THROWAWAY_ADDR`, and stops both by PID when the command ends.

## Framework conventions

- **Read the installed framework docs first.** Never guess a Laravel for
  Rust API from Laravel PHP or another Rust framework. The
  `writing-laravel-rust-apps` skill locates the Markdown docs bundled with
  the installed `laravel-rust` version
  (`node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs`).
  Where a skill and the bundled docs disagree, the docs win
  (`.claude/rules/laravel-rust.md`).
- Check sibling files before adding code and match the existing patterns.
  Organise by domain; keep a model's factory and policy in the model's file;
  group small sets of events or listeners.
- Keep handlers lean and resource-oriented (`index`, `show`, `create`,
  `store`, `edit`, `update`, `destroy`). An operation that does not fit
  gets a focused sub-resource handler module, not a custom verb.
- Write direct, idiomatic Rust: domain names, short cohesive functions,
  shallow structure, no speculative repositories or wrappers. Comments only
  for a non-obvious why (`.claude/rules/comments.md`).
- Tests are HTTP feature tests (`app.get`, `app.post`) with subsystem fakes
  (`queue::fake`, `mail::fake`), and direct tests for jobs, listeners and
  scheduled logic. Verify with real tests, never throwaway scripts, and do
  not test the framework itself.

## Framework skills

Load the skill under `.agents/skills/` (visible to Claude Code through
`.claude/skills/`) for the area you work on:

- `writing-laravel-rust-apps`: the version-matched docs, application
  structure, resource handlers, action functions, Rust style.
- `database-and-models`: models, typed queries, relationships,
  forward-only migrations, the schema builder, factories.
- `validation-and-input`: typed request bodies (`Valid<T>`), query structs
  (`Query<T>`), authorization hooks, custom rules.
- `auth-and-authorization`: session and request authentication, auth
  pages, `#[policy]` structs, permission checks.
- `queues-and-workflows`: queued jobs, durable workflows, events,
  listeners, scheduled tasks.
- `testing-laravel-rust-apps`: feature tests, database and factory setup,
  fakes, direct tests of jobs and scheduled code.
- `inertia-frontend`: Inertia v3 with React and TypeScript pages, forms,
  shared props, Vite Plus assets.
- `upgrading-laravel-rust`: upgrading `laravel-rust` with the bundled
  `docs/upgrade.md`.

## Working discipline

| Topic | Rule file |
|---|---|
| The tracker loop, types, priorities, labels, milestones | `.claude/rules/issue-workflow.md` |
| Sub-issues and dependencies | `.claude/rules/issue-relationships.md` |
| No board | `.claude/rules/project-board.md` |
| Specifications and vendoring | `.claude/rules/spec-adherence.md`, `.claude/rules/vendored-inputs.md` |
| Rust | `.claude/rules/rust-style.md` |
| Laravel for Rust | `.claude/rules/laravel-rust.md` |
| Inertia, React, accessibility | `.claude/rules/inertia-react-ui.md` |
| Tests | `.claude/rules/testing.md` |
| Financial correctness | `.claude/rules/reliability.md` |
| Tenant isolation and encryption | `.claude/rules/tenant-isolation-and-encryption.md` |
| Authentication (OIDC) and OWASP | `.claude/rules/auth-security.md` |
| Post-quantum cryptography | `.claude/rules/post-quantum.md` |
| CI/CD and supply chain | `.claude/rules/ci-cd.md` |
| Changelog fragments | `.claude/rules/changelog.md` |
| Comments and SPDX headers | `.claude/rules/comments.md` |
| Prose | `.claude/rules/writing-style.md` |

## The tracker

- GitHub Issues on `OpenHospi/OpenCash` is the work list. The issue type
  (`Bug`, `Feature`, `Task`) and the organisation's `Priority` and `Effort`
  fields carry type, priority and effort; labels carry the rest. File an
  issue with `scripts/gh/fields.sh new <type> <priority> <effort> …`, set
  relationships with `scripts/gh/rel.sh`.
- Read an issue with `gh issue view <n> --json title,body,comments --jq
  '.title, .body, (.comments[] | "--- comment ---", .body)'`, never with
  `--comments`.
- Work the current milestone only; an issue found on the way goes in the
  current milestone and is fixed before the cut.

## Branches, commits, pull requests

- `<type>/<kebab-slug>` branches with the Conventional Commits types
  (`feat`, `fix`, `chore`, `docs`, `refactor`, `perf`, `test`, `ci`,
  `build`, `release`); the pull-request title is a Conventional Commits
  header. Work in a worktree under `.claude/worktrees/<name>`.
- Stage named paths only; several sessions may share this checkout.
- Commit with `git commit -s`: every commit carries a `Signed-off-by:`
  line under the DCO, and the `dco` check refuses a PR without it. The
  sign-off is the author's certificate, never AI attribution.
- The PR body names its issue with `Closes #<n>`, one keyword per issue.
  Arm auto-merge as its own command, `gh pr merge <n> --auto`. Never
  `--admin`.
- A user-visible change adds a fragment under `changelog.d/`; otherwise the
  PR carries `no-changelog`.
<!-- REUSE-IgnoreStart -->
- An SPDX header (`SPDX-FileCopyrightText: OpenHospi`,
  `SPDX-License-Identifier: MIT`) opens every hand-written file;
  Markdown carries it as HTML comments.
<!-- REUSE-IgnoreEnd -->
- Repository text is English. The user-facing UI is Dutch and English
  (no German planned); every UI string goes through translation.

## Never

- Never let admin or platform code read a tenant's ledger data, keys or
  documents; never add a code path that decrypts tenant data without the
  tenant's own key context, and never build support access.
- Never store money as a float; never post an unbalanced journal entry;
  never update or delete a posted entry (correct it with a new one).
- Never commit a secret, a key, a token, a `.env` file, or real financial or
  personal data (a real IBAN, a real member list, a real KvK extract).
  Fixtures are synthetic.
- Never edit a vendored specification, a generated file, `Cargo.lock` or
  `package-lock.json` by hand.
- Never invent or complete a requirement; flag it and ask the owner.
- Never design pricing, plans, subscriptions, paywalls or billing.
- Never build a filing integration with the Belastingdienst (Digipoort,
  SBR submission).
- Never invent or change brand colours, the logo or typography; take them
  from `assets/brand/`.
- Never send ledger data, amounts tied to a person, or personal data to
  Sentry or any other telemetry.
- Never add AI or Claude attribution to a commit, PR, issue, comment,
  changelog fragment or release text: no `Co-Authored-By` trailer, no
  "Generated with" line.
- Never force-push `main`, skip a gate with `--no-verify`, or weaken a test
  to go green.
- Never make an unsigned commit or tag: no `commit.gpgsign=false`, no
  `--no-gpg-sign`, no `--no-sign`.
- Never change another repository from here.
