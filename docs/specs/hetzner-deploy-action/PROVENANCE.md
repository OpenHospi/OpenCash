<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: hetzner-deploy-action

Vendored verbatim by `scripts/vendor/hetzner-deploy-action.sh`. Never edit
a file here: change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/Vernum-Projecten/hetzner-deploy-action>
- Pin: tag `v1.1.0`, commit `aae53d2aa7d2b1e99734798ab716a57cff07c3e5` (committed 2026-09-18T11:32:34Z), the commit
  `.github/workflows/deploy.yml` uses
- Fetched: 2026-12-17
- Licence: Apache License 2.0, the repository's `LICENSE`, vendored beside
  this file. The files are unmodified.
- Layout: the upstream paths, unchanged
- Files: 4
- Tree digest (sha256 over the sorted per-file `sha256  path` listing,
  `PROVENANCE.md` excluded): `4f97fe1995e1449b355bbb71f6428a0bb56d8da145a7bf1545eac8e0c06eac3a`

## What is here

The inputs, the restricted-command path and the verification that
`.github/workflows/deploy.yml` and `deploy/hetzner/README.md` rely on:

- `LICENSE`
- `README.md`
- `action.yml`
- `deploy.sh`

## Refresh

1. When Dependabot moves the action in `.github/workflows/deploy.yml`, move
   the "hetzner-deploy-action source" row of docs/VERSIONS.md to the same tag
   and commit (`gh api repos/Vernum-Projecten/hetzner-deploy-action/git/ref/tags/<tag>`, dereferenced).
2. Run `scripts/vendor/hetzner-deploy-action.sh`, read the diff against the
   workflow, and run `scripts/checks/versions.sh`.
