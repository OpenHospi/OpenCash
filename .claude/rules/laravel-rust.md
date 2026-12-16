---
paths:
  - "src/**"
  - "database/**"
  - "tests/**"
  - "build.rs"
  - "Cargo.toml"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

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
Known case: the skills write `AnyTransaction` and `AnyConnection`; laravel-rust
0.3 renamed them to `Transaction` and `Connection` (`docs/upgrade.md`), and
the scaffold's migrations use the new names. Report such a drift as an
`upstream-report` issue; never edit the shipped skills
(`generated_file_guard.sh` refuses it).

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

- Forward-only: there is no `down` and no rollback. A schema change is a new
  migration made with `laravel make:migration <name>` (`/db-migration`).
- A migration that has reached a released version is never edited or
  renamed; one that is on no release yet is fixed in place and the local
  database rebuilt with `laravel migrate:fresh`.
- `database/schema/*.sql` is written by `laravel schema:dump`; never by
  hand.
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
