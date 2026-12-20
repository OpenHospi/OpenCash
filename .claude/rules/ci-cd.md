---
paths:
  - ".github/**"
  - "scripts/**"
  - "deploy/**"
  - "Dockerfile"
  - "Containerfile"
  - "compose*.y*ml"
  - "deny.toml"
  - "package.json"
  - "Cargo.toml"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# CI/CD and supply-chain discipline

No specification governs this: our own design, grounded in the OWASP GitHub
Actions Security Cheat Sheet, SLSA v1.0, OpenSSF Scorecard and Sigstore. The
pipeline is GitHub Actions on `OpenHospi/OpenCash`. OpenCash runs at Hetzner
in the EU as one compiled binary, its `queue:work` worker and the scheduler
(`laravel-rust` `deployment.md`); the deployment design is recorded in
`docs/ARCHITECTURE.md`.

## Workflow security (every workflow)

- **Every `uses:` is pinned to a full commit SHA** with a trailing
  `# vX.Y.Z` comment; Dependabot bumps them. Resolve the SHA from the tag
  when you add it (`gh api repos/<owner>/<repo>/git/ref/tags/<tag>`), never
  from memory.
- **`permissions: {}` at workflow level**, the minimum granted per job.
- **`persist-credentials: false`** on every checkout that does not push.
- **No `${{ }}` interpolation inside `run:`**; pass context through `env:`.
- **No `pull_request_target`** with a checkout of the PR head.
- **Publishing lanes restore no cache.**
- `actionlint`, `zizmor --min-severity=low` over `.github/workflows/` and
  `shellcheck --severity=style` over tracked shell scripts (the
  `.claude/hooks/` included) run in CI.

## The gate

`ci.yml` mirrors the local gate: `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings`, `cargo test` against a
PostgreSQL service, `cargo deny check`, `npm ci`, `npm run types:check`,
`npm run check`, `npm run build`, `scripts/checks/versions.sh`, and the
Playwright journeys with the axe scan once they exist. The toolchain in CI
comes from `rust-toolchain.toml` and `.node-version`, never a floating
`stable` or a different Node major. A changelog guard fails a PR with no
`changelog.d/` fragment unless it carries `no-changelog`, and
`scripts/release/changelog.sh --check` refuses a fragment that is not one
Markdown list item.

Pull requests merge with auto-merge armed (`gh pr merge <n> --auto`) once
the required checks pass; `--admin` is refused by
`.claude/hooks/block_dangerous.sh`. The `main` ruleset requires a merge
queue and the single `conclusion` check of `ci.yml`, which also runs on
`merge_group`.

## Supply chain

- **Locked versions:** `package.json` carries an exact version or a caret
  range on one, as the official Laravel scaffold does (`versions_guard.sh`);
  never a wider range or a tag. `package-lock.json` and `Cargo.lock` are
  committed and decide what is installed: CI installs with `npm ci` and
  builds with `--locked`.
- **A new dependency** is checked live for its version, licence (permissive,
  gated by `deny.toml`) and maintenance before it is
  added, and pinned to a version published at least a day earlier unless an
  advisory forces it.
- **Releases** carry build provenance and an SBOM attested keylessly
  (`actions/attest`), and are immutable: a bad cut is fixed by a new patch
  version, never a retag (`never-delete-tags.md`).
- **Images and service images** in CI and deployment are pinned by digest.

## Secrets

Never put a secret in a workflow file, a Compose file, an image layer or a
log. Deployed instances read secrets from files or the environment of the
host; CI uses repository secrets or OIDC federation. The Sentry DSN is
configuration, never committed with a value.

## Never

- Never unpin a `uses:`, widen permissions without cause, interpolate
  context into `run:`, or restore a cache in a publishing lane.
- Never weaken a gate to go green; fix the cause.
- Never add AI or Claude attribution to a commit, PR, workflow or release.
