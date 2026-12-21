<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Release checklist

A release is the milestone `vX.Y.Z` with zero open issues and pull requests,
cut from `main`. Follow the steps in order and stop at the first one that
fails: fix the cause, then start again from that step. `/release` walks this
list. Below, `X.Y.Z` is the version without the `v`.

## 1. The milestone is empty

```sh
gh api repos/OpenHospi/OpenCash/milestones \
  --jq '.[] | select(.title == "vX.Y.Z") | {number, open_issues, closed_issues}'
gh pr list --search 'milestone:vX.Y.Z' --state open
```

`open_issues` is 0 and no pull request is open. A straggler moves to the
next milestone with a comment saying why, and the next milestone exists
with a due date.

## 2. `main` is green and the pins agree

```sh
gh run list --branch main --workflow ci.yml -L 1
bash scripts/checks/versions.sh
bash scripts/release/changelog.sh --check-preview
```

The last run on `main`'s head concluded `success`, the pins match
`docs/VERSIONS.md`, and the fragments under `changelog.d/` fold into a valid
section. Every `security` fragment names its advisory, and no fragment
claims what no test shows.

## 3. The changelog and the version bump

In a worktree on `release/vX.Y.Z`, branched from `origin/main`:

```sh
bash scripts/release/changelog.sh --assemble X.Y.Z "$(date +%F)"
# set version = "X.Y.Z" under [package] in Cargo.toml, then:
cargo update --workspace
```

`--assemble` writes the `## [X.Y.Z] - <date>` section of `CHANGELOG.md` and
removes the fragments; `cargo update --workspace` moves only OpenCash's own
entry in `Cargo.lock`. Commit with `git commit -s`, open the pull request
`release: vX.Y.Z` with the `no-changelog` and `no-issue` labels, arm
auto-merge, and wait for the merge queue to land it.

The `release/*` branches are protected: once the pull request is queued the
branch takes no push, never a force push and never a merge commit. If a
pull request with a changelog fragment merges after the cut and before the
release pull request, close it and cut again from `origin/main` on a new
branch (`release/vX.Y.Z-cut`), so the changelog names everything the tag
ships.

## 4. The tag

On the squashed release commit on `main`:

```sh
git fetch origin
git tag -s vX.Y.Z -m "vX.Y.Z" <the release commit on origin/main>
git push origin vX.Y.Z
```

The tag is signed and never moved or deleted; a bad cut is superseded by the
next patch version (`.claude/memory/never-delete-tags.md`).

## 5. The release workflow

The tag starts `.github/workflows/release.yml`. It refuses a tag whose
version differs from `Cargo.toml`, that is not on `main`, that has no
`CHANGELOG.md` section, or whose milestone is missing or not empty. On a
native Ubuntu 24.04 runner per target it builds the assets, the SSR bundle
and the binary with `--locked` and no cache, and packs
`opencash-X.Y.Z-<target>.tar.gz`: the binary, `public/`,
`resources/views/`, `bootstrap/ssr/`, `LICENSE`, `NOTICE`, `CHANGELOG.md`
and `migrations.sha256` (the sha256 of each migration source and of
`database/rgs/`). The targets are `aarch64-unknown-linux-gnu` for the Arm
production server (a Hetzner CAX) and `x86_64-unknown-linux-gnu`, free on a
public repository's runners; both need glibc 2.39 or newer.

It then writes the SPDX SBOM `opencash-X.Y.Z.spdx.json` and `SHA256SUMS`,
attests build provenance and the SBOM with `actions/attest`, uploads all of
it to a draft release with the `CHANGELOG.md` section as its notes, checks
the draft against `SHA256SUMS` and publishes it. Release immutability is
on, so the published tag and assets cannot change. Last, it closes the
milestone and starts the Deploy workflow for the tag, which waits for its
reviewer in the environment `production`. The deploy rebuilds an empty
production database when a migration it ran changed, and refuses the
release when the database holds data (`deploy/hetzner/README.md`,
"Deploying and going back").

```sh
gh run watch "$(gh run list --workflow release.yml -L 1 --json databaseId --jq '.[0].databaseId')"
```

## 6. Verify the release

```sh
gh release download vX.Y.Z --dir /tmp/opencash-vX.Y.Z
cd /tmp/opencash-vX.Y.Z && sha256sum -c SHA256SUMS
gh attestation verify opencash-X.Y.Z-aarch64-unknown-linux-gnu.tar.gz --repo OpenHospi/OpenCash
gh attestation verify opencash-X.Y.Z-aarch64-unknown-linux-gnu.tar.gz --repo OpenHospi/OpenCash \
  --predicate-type https://spdx.dev/Document/v2.3
gh release view vX.Y.Z --json isImmutable --jq .isImmutable
```

The checksums match, both attestations verify, and the release reports
itself immutable.

## 7. The milestone is closed

```sh
gh api 'repos/OpenHospi/OpenCash/milestones?state=all' \
  --jq '.[] | select(.title == "vX.Y.Z") | .state'
```

The workflow closed it once the release was published
(`.claude/memory/release-closes-milestone.md`). If a step after the release
failed, close it with
`gh api -X PATCH .../milestones/<number> -f state=closed`. The next
milestone is open with a due date
(`.claude/memory/next-milestone-always.md`).

This checklist ends at a verified, published release. Its Deploy run waits
for the owner's approval (`deploy/hetzner/README.md`, "Deploying and going
back").
