---
name: release
description: Walks the release cut for a vX.Y.Z milestone (milestone empty, main green, changelog fragments assembled, tag, release artefacts with provenance, deployment) and reports each step. Use when the owner calls a release cut or asks "can we release".
allowed-tools: Read, Grep, Glob, Bash
argument-hint: "<vX.Y.Z>"
disable-model-invocation: true
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# /release

The procedure of record is `docs/release.md`. Read it in full and run its
steps in order for `$ARGUMENTS`, running every command yourself. Stop at the
first step that fails: report it with its output and do not run a later
step. Never retag; a bad cut is fixed by a new patch version
(`.claude/memory/never-delete-tags.md`).

- Steps 1 and 2 (milestone, green `main`, pins, changelog preview) only read.
- Step 3 opens the `release/vX.Y.Z` pull request and waits for its merge.
- Step 4 pushes the signed tag only after step 3 merged; the tag starts
  `.github/workflows/release.yml`, which builds, writes the SBOM, attests
  provenance and the SBOM with `actions/attest`, publishes the immutable
  release and closes the milestone; it refuses a tag whose milestone is not
  empty.
- Step 6 verifies the checksums, both attestations and immutability; step 7
  checks the milestone is closed.
- Deployment is not part of the cut; it needs the owner's go-ahead.

## Report

One line per step with PASS, FAIL or SKIPPED(reason), and the command output
for each FAIL. No attribution in the tag message or the release notes.
