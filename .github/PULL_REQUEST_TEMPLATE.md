<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

## What changed and why

<!-- Describe the change and the reason for it. -->

Closes #NNN

<!-- A pull request that delivers part of an issue that stays open names it with `Refs #NNN` instead. -->

## Checklist

- [ ] Every commit is signed off under the [Developer Certificate of Origin](https://github.com/OpenHospi/OpenCash/blob/main/DCO) (`git commit -s`).
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.
- [ ] `npm run check`, `npm run types:check` and `npm run build` pass when the frontend changed.
- [ ] A change to the interface was checked with the keyboard alone, and with a screen reader where it changes forms, tables or announcements; the description says how ([ACCESSIBILITY.md](https://github.com/OpenHospi/OpenCash/blob/main/ACCESSIBILITY.md)).
- [ ] Every bookkeeping or fiscal rule the change adds cites its source (a BW article, the AWR, Belastingdienst guidance), never memory.
- [ ] No classical-only key exchange or signature is added (`bash scripts/checks/post-quantum.sh`).
- [ ] Every refusal the change adds has an asserted negative test, and no test was weakened to pass.
- [ ] Shell and workflow files are clean: `shellcheck --severity=style`, `actionlint`, `zizmor --min-severity=low .github/`.
- [ ] A change a user sees adds a fragment, `changelog.d/<issue>-<kebab-slug>.<section>.md` (`changelog.d/README.md`); a change with no such effect carries the `no-changelog` label.
- [ ] No real financial data, member data, IBAN, API key or password in a fixture, test or example.
- [ ] Every commit is signed.
