---
paths:
  - "src/**"
  - "database/**"
  - "tests/**"
  - "build.rs"
  - "Cargo.toml"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Laravel for Rust

OpenCash is built on Laravel for Rust (the `laravel-rust` crate, beta 0.x on
Axum and Tokio). The framework ships its documentation inside the crate, and
the scaffold ships eight skills under `.agents/skills/`, visible to Claude
Code through the symlinks in `.claude/skills/`.

## Where the answer comes from

1. **The Markdown docs bundled with the installed crate version**, located
   with `node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs`
   (start at `documentation.md`). They are the oracle for every framework
   API, and they are vendored under `docs/specs/` at the pinned version.
2. **The framework skills** for the area you touch:
   `writing-laravel-rust-apps`, `database-and-models`,
   `validation-and-input`, `auth-and-authorization`,
   `queues-and-workflows`, `testing-laravel-rust-apps`,
   `inertia-frontend`, `upgrading-laravel-rust`.
3. **The crate source** in the cargo registry, for what the docs leave out.

Never guess an API from Laravel PHP or from another Rust framework. Where a
skill and the bundled docs disagree, the docs of the installed version win.
Report such a drift as an `upstream-report` issue; never edit the shipped
skills (`generated_file_guard.sh` refuses it). An upgrade copies the eight
skills verbatim from the starter kit `laravel/rust` at the tag of the new
version (`.agents/skills/` at `v<version>`), and `docs/VERSIONS.md` records
the commit.

## Framework capabilities first

Before writing code of our own, search the bundled docs and the crate's
`CHANGELOG.md` for a framework feature that already does it, and use that.
Own code stays only where the docs show the framework does not reach (below),
and the pull request says which page was checked. Every framework upgrade
reads the new changelog and docs again for features that replace our code.

## Conventions (from the scaffold, held here)

- Check sibling files first and match the existing pattern. Organise by
  domain; keep a model, its enums, its policy and its factory in
  `src/models/<model>.rs`.
- Handlers are resource-oriented and lean: `index`, `show`, `create`,
  `store`, `edit`, `update`, `destroy`. Anything else is a focused
  sub-resource module. Domain operations live in `src/actions/<domain>/`.
- Input is typed: `Valid<T>` bodies, `Query<T>` query structs, fill structs
  (`#[laravel::input(fills = …)]`) so an untrusted field is never
  mass-assigned.
- Models are queried with typed columns; relationships are eager-loaded
  with `.with(...)`; raw SQL binds every parameter and allow-lists any
  user-chosen sort column.
- Every queued job has a stable `#[job(name = "<domain>.<job>")]`, so a
  renamed or moved type never leaves a queued job unresolvable
  (`queues.md`, "Job names").
- Use the official CLI for every artefact it manages:
  `laravel make:migration`, `laravel make:*`, `laravel migrate`
  (`official-cli-tooling-first.md`).

## Migrations

- Forward-only: there is no `down` and no rollback (`migrations.md`,
  "Changing a migration that has run").
- **A migration that shipped in a release is never edited, renamed or
  removed** (owner, 2026-12-21: forward only since v0.3.2, production for
  real verenigingen from v0.4.0; production is never rebuilt), and neither
  is a file it loads, such as `database/rgs/`. A schema change, a fix of a
  released migration included, is a new migration made with `laravel
  make:migration <name>` (`/db-migration`), and a change that rewrites
  existing rows carries a test that runs it on seeded rows.
  `scripts/checks/released-migrations.sh` fails CI when a branch changes a
  file of the newest release's migrations. A migration that has not shipped
  may still be edited in its branch. The set holds the migrations in
  dependency order.
- The schema builder (`schema.md`) writes tables, columns, keys, indexes and
  checks; raw SQL only for what it lacks (row-level security, policies,
  triggers, partial indexes, `NULLS NOT DISTINCT`, grants), each with a
  short why.
- No schema dump is committed: `database/schema/` holds only `.gitkeep`. A
  dump is the framework's squash, loaded before the migrations of every new
  database (`migrations.md`, "Squashing migrations"), so it would be a
  second copy of the schema. Squashing is a decision of its own; until then
  nobody runs `laravel schema:dump` into the repository, and a dump is never
  written by hand.
- A session never runs `migrate --force` (the production path).

## Beta framework

`laravel-rust` is 0.x: a minor release may break the API. An upgrade is its
own issue and pull request, run with the `upgrading-laravel-rust` skill and
the bundled `docs/upgrade.md`, with `cargo clippy` and `cargo test` green
after it. The version is pinned in `docs/VERSIONS.md`. A framework defect is
an `upstream-report` issue with a minimal reproduction; never patch the
crate in the registry.

## Where the framework does not reach

Per-tenant OIDC configuration (`auth-security.md`), tenant isolation and
envelope encryption (`tenant-isolation-and-encryption.md`) and post-quantum
TLS (`post-quantum.md`) are not framework features. Build them on the
framework's extension points (the `social::Driver` trait, middleware,
policies, services), read in the bundled docs first, never by forking the
framework.
