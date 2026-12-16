---
paths:
  - "src/**/*.rs"
  - "tests/**/*.rs"
  - "database/**/*.rs"
  - "build.rs"
  - "Cargo.toml"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Rust style

The Laravel for Rust conventions in `laravel-rust.md` come first; this file
adds the family rules that hold on top of them. No specification governs
these: our own design.

## One owner per concept

- **Share knowledge and decisions, never text that only looks alike.** Two
  copies that change for the same reason (one booking rule, one rounding
  rule, one access rule) move to one owner in the same change. Pieces with
  different reasons to change stay apart, however alike they read.
- **The owner is the module that owns the concern** (`src/models/`,
  `src/actions/<domain>/`, `src/support/<domain>/`), never a `util`,
  `helpers` or `common` module, and never a function that takes a flag to
  choose between two behaviours.
- One copy is fine, two are looked at, three are extracted.

## A function decides something

A function exists because it validates, branches, converts, owns a resource
or names a concept its callers need. A function whose body only forwards to
another call (arguments passed through, at most `?`, `.await`, `Ok(..)` or
`.into()` around it) is removed and its callers call the target. Trait
implementations, `main`, and a constructor that fixes an argument are not
forwarders.

## File size

A hand-written Rust file stays within 800 lines. A file that grows toward it
splits by concern into a module folder, without moving a public item to a
new path and without a `pub use` kept for an old path. A split changes no
behaviour; a defect found on the way is filed, not fixed in the split.

## Types carry the invariants

- Money is a newtype over an integer number of cents (`i64`) or an exact
  decimal type, never `f32` or `f64` (`reliability.md`). Arithmetic on it is
  checked; an overflow is an error, never a wrap.
- Identifiers are newtypes (`TenantId`, `KostenplaatsId`, `JournalEntryId`),
  so a kostenplaats id can never be passed where a tenant id is expected.
- A state machine is an enum, and a `match` on it is exhaustive (no `_`
  arm that hides a new state).
- Parse at the boundary into a type that cannot hold an invalid value; trust
  the type inside.

## Errors

- Library-level errors are `thiserror` enums the caller can match on; a
  message string is never the error.
- `unwrap`, `expect` and `panic!` do not appear outside tests and startup
  configuration checks. Index with `get` where a miss is possible.
- No silent fallback: never turn an error into a zero, an empty list or a
  default that a caller would show as a real answer.

## Lints

`cargo clippy --all-targets -- -D warnings` is the gate. A lint finding is
fixed, never silenced with `#[allow]` or `#[expect]` in production code
(`no-lint-suppressions-in-source.md`); a test file may carry one with a
written reason.

## Efficiency

No needless `clone`, `to_owned` or `collect` into a temporary; borrow where
the lifetimes allow; no per-request allocation a reused buffer or a
borrowed view avoids (`efficiency-first-rust.md`). Correctness of the money
comes first; speed never trades it away.

## Dependencies

A new crate is checked live first (`cargo info <crate>`, `cargo add
<crate> --dry-run`), never pinned from memory (`verify-versions-live.md`).
Nothing the framework already provides is added a second time; a vetted
crate is preferred over a hand-rolled primitive, and cryptography is never
hand-rolled (`post-quantum.md`). `deny.toml` (cargo-deny) gates licences,
advisories and sources.
