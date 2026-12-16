---
paths:
  - "src/**"
  - "tests/**"
  - "database/**"
  - "resources/**"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Testing discipline

People file their tax returns and close their books from what OpenCash
computes. A wrong number is worse than a loud failure, so every booking
rule, tax rule and access rule is pinned by a test, and every refusal is an
asserted negative test. When a test and the governing source disagree, the
source decides; a gap in the source or in the draft requirements is raised
on the tracker, never settled by picking a value.

## The hard rule

- Never weaken, skip or delete an existing test to make a build pass: no
  `#[ignore]` without an issue, no loosened assertion, no lowered threshold.
- Never edit a test to route around a bug it exposes. If the fix is
  unclear, leave it failing, mark it `#[ignore = "TODO(#N): …"]` naming its
  issue, and say so in the PR.
- A test that encodes a rule cites it in its name or a comment
  (`refuses_an_unbalanced_entry`, `// NOTE: BW 2:10 lid 3, bewaarplicht 7
  jaar`).
- A scenario the design cannot handle is a design finding, filed and
  reported; never worked around with direct SQL or a looser policy in the
  test (`findings-drive-redesign.md`).

## Levels

| Level | What | Tool | Where |
|---|---|---|---|
| Unit | money arithmetic and rounding, the double-entry invariant, VAT and other generated rules with their validity periods, budget checks, key wrapping and signature verification | `cargo test` | `tests/it/` of the crate, or `src/<module>/tests.rs` for a private rule |
| Feature | handlers through HTTP (`app.get`, `app.post`) with the framework fakes (`queue::fake`, `mail::fake`), per role and per tenant | `#[laravel::test]` | `tests/it/` |
| Isolation | a user of tenant A reaches nothing of tenant B; a member without a role reaches only the own declaraties; the admin role reads no ledger table | `#[laravel::test]` | `tests/it/` |
| Integration | Mollie, Congressus, PSD2 and KvK clients against recorded, synthetic responses at the HTTP layer; webhooks replayed twice | `cargo test` | `tests/it/` |
| End to end and accessibility | the main journeys in a browser, with the axe scan (WCAG 2.2 A and AA) on every page | Playwright | `tests/e2e/` |

Where a Rust test goes (owner, 2026-12-15):

- **`tests/it/<topic>.rs` by default,** and always for `#[laravel::test]`
  (`testing.md` of the framework: "Place integration tests in the `tests/`
  directory"). `tests/it/main.rs` only declares the modules. One binary
  links once and runs in parallel; every other file directly under `tests/`
  would be a crate of its own.
- **`src/<module>/tests.rs` when the rule under test is private** and the
  public API cannot reach its cases. The source holds one line,
  `#[cfg(test)] mod tests;`. Rust lets only a unit test see private items
  (The Rust Programming Language, chapter 11.3), and an item never becomes
  `pub` only for a test.
- **Never a test body between the code** of a source file.

Direct tests cover jobs, listeners and scheduled logic in their own test
files, as the `testing-laravel-rust-apps` skill describes. Do not test the
framework itself.

## The test databases

- Each `#[laravel::test]` runs in a transaction that never commits, so a
  deferred constraint (the balance trigger, the standard kostenplaats, the
  `accounts (vereniging_id, number_length)` foreign key) only runs when the
  test calls `check_now()` from `tests/it/database.rs` before it asserts.
- The framework keeps its test database copies between runs and rebuilds
  them only when the application's code changes. A test that must commit
  runs through `with_own_database` in `tests/it/database.rs`, never in the
  borrowed copy, so the next run starts from the same rows.
- A change to a seeder or another file the copies are built from needs
  `touch src/app.rs` before `cargo test`, or the old copies stay.

## What every financial change proves

- An entry whose debits and credits differ is refused, and nothing of it is
  stored.
- A posted entry cannot be updated or deleted; a correction is a new entry
  that references the original.
- Totals, VAT and budget figures computed from a fixed synthetic set match
  hand-computed expected values written in the test, at, just below and
  just above every threshold, and for a booking on either side of a rule's
  validity date.
- A webhook or import processed twice books once.

## Test data

Synthetic only. No real IBAN (generate a checksum-valid IBAN for the test
and mark it synthetic in the fixture), no KvK number of a real organisation
in a fixture, no real member, no real amount from a real
vereniging. Hosts and e-mail addresses are under `example.test` or
`example.org`. Keys are generated for the tests, never a deployed key.

## Time

Time is injected. Financial years, VAT periods, retention dates and token
expiry are tested with a fixed clock, at each boundary, in the
`Europe/Amsterdam` time zone where the rule is stated in local dates.

## The standing bar

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test`, `npm run types:check`, `npm run check` and `npm run build` are
green before a PR opens, run by you and quoted; never claim a green you did
not see.
