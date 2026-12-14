---
name: release
description: Walks the release cut for a vX.Y.Z milestone (milestone empty, main green, changelog fragments assembled, tag, release artefacts with provenance, deployment) and reports each step. Use when the owner calls a release cut or asks "can we release".
allowed-tools: Read, Grep, Glob, Bash
argument-hint: "<vX.Y.Z>"
disable-model-invocation: true
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# /release

The procedure of record is `docs/release.md`; read it in full and follow it
in order. If it does not exist yet, stop and say so: a release without its
checklist is not cut, and writing that checklist is its own issue.

## Before the cut

1. **The milestone** `$ARGUMENTS` exists and holds no open issue or PR:
   `gh api repos/OpenHospi/OpenCash/milestones --jq '.[] | select(.title ==
   "<vX.Y.Z>") | {open_issues, closed_issues, due_on}'`. A straggler moves to
   the next milestone with a comment saying why
   (`.claude/memory/next-milestone-always.md`).
2. **`main` is green:** every workflow on main's head concluded `success`
   (`gh run list --branch main -L 5`).
3. **The changelog fragments** under `changelog.d/` assemble into a valid
   section (`.claude/rules/changelog.md`); every `security` fragment names
   its advisory.
4. **The pins agree:** `scripts/checks/versions.sh` passes, and
   `laravel-rust`, Rust and Node match `docs/VERSIONS.md`.
5. **No claim without a test:** nothing in the release notes or on the
   landing page claims a property (post-quantum, isolation, a tax rule) that
   no test shows.

## The cut

Follow `docs/release.md`: assemble the changelog, set the version in
`Cargo.toml` with the release script, tag `vX.Y.Z` on the merge commit, and
let the release workflow build the binary and assets, attest provenance and
the SBOM, and publish (`.claude/rules/ci-cd.md`). Never retag; a bad cut is
fixed by a new patch version (`.claude/memory/never-delete-tags.md`).

## After the cut

- Verify the attestation of each artefact (`gh attestation verify`).
- Deployment to Hetzner follows `docs/release.md`, by the owner or with the
  owner's go-ahead. Production migrations run once, from one host, with the
  compiled binary, inside the deployment script; a session never runs them.
- Check the milestone is closed and the next one exists.

## Report

One line per step with PASS, FAIL or SKIPPED(reason), and the command output
for each FAIL. No attribution in the tag message or the release notes.
