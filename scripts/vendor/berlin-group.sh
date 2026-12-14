#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/berlin-group.sh
#
# Vendors the Berlin Group NextGenPSD2 XS2A Framework OpenAPI document (Core
# PSD2 Compliancy) into docs/specs/berlin-group-nextgenpsd2/: from
# the-berlin-group/nextgenpsd2 on GitLab at the commit the "Berlin Group
# NextGenPSD2 source" row of docs/VERSIONS.md pins, with the repository's
# LICENCE and README (which carries the licence notice). The OpenAPI files
# are CC BY 4.0 and the framework documents CC BY-ND 4.0; both allow a
# verbatim copy with attribution, which PROVENANCE.md gives.
#
# Usage:
#   scripts/vendor/berlin-group.sh          fetch and stamp
#   scripts/vendor/berlin-group.sh --check  fetch nothing; check the tree
#                                           against its pin
#
# Requires: curl, tar, shasum, jq.
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/berlin-group-nextgenpsd2"
pin="$(corpus_pin_cell "Berlin Group NextGenPSD2 source")"
repo="$(corpus_pin_repo "$pin")"
commit="$(corpus_pin_commit "$pin")"
want_digest="$(corpus_pin_sha256 "$pin")"
spec="Core PSD2 Compliancy/psd2-api_v1.3.16-2025-11-27.openapi.yaml"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    corpus_check_pin "$dest/PROVENANCE.md" Pin "commit $commit"
    corpus_check_pin "$dest/PROVENANCE.md" Mode "vendored"
    corpus_check_tree "$dest/repository" "$dest/PROVENANCE.md" "Repository tree digest"
    got="$(corpus_tree_digest "$dest/repository")"
    [[ "$got" = "$want_digest" ]] || corpus_fail "$dest/repository hashes to $got, $corpus_matrix pins $want_digest"
    [[ -f "$dest/repository/$spec" ]] || corpus_fail "$dest/repository/$spec is missing"
    stray="$(find "$dest" -mindepth 1 -maxdepth 1 ! -name repository ! -name PROVENANCE.md | head -n1)"
    [[ -z "$stray" ]] || corpus_fail "$stray is not part of the vendored repository files"
    corpus_check_done "$dest at $commit"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/berlin-group.sh [--check]" ;;
esac

corpus_require curl tar shasum jq

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

project="${repo//\//%2F}"
say "$repo at $commit (GitLab)"
corpus_download "https://gitlab.com/$repo/-/archive/$commit/${repo##*/}-$commit.tar.gz" "$tmp/corpus.tar.gz" ||
  die "download of $repo at $commit failed"
mkdir -p "$tmp/tree"
tar -xzf "$tmp/corpus.tar.gz" -C "$tmp/tree"
src="$tmp/tree/${repo##*/}-$commit"
[[ -d "$src" ]] || die "the archive of $repo does not carry commit $commit"
archive_sha="$(corpus_sha256 "$tmp/corpus.tar.gz")"

meta="$(corpus_get "https://gitlab.com/api/v4/projects/$project/repository/commits/$commit")" ||
  die "cannot read commit $commit of $repo"
committed="$(jq -r '.committed_date // empty' <<< "$meta")"
title="$(jq -r '.title // empty' <<< "$meta")"
newest="$(corpus_get "https://gitlab.com/api/v4/projects/$project/repository/commits?per_page=1" | jq -r '.[0].id // empty')"
[[ "$newest" = "$commit" ]] || say "note: $repo is at $newest, the pin $commit"

grep -q '^Attribution-NoDerivatives 4.0 International' "$src/LICENCE" ||
  die "LICENCE is no longer CC BY-ND 4.0; read it and record the new terms"
grep -qF 'Any OpenAPI files offered on this page are bound by “Creative Commons Attribution 4.0 International Public License”' "$src/README.md" ||
  die "README.md no longer carries the CC BY 4.0 notice for the OpenAPI files; read it and record the new terms"
version="$(awk '/^  version:/ { gsub(/"/, "", $2); print $2; exit }' "$src/$spec")"
[[ "$version" = "1.3.16_2025-11-27" ]] || die "$spec declares version '$version'"

rm -rf "$dest"
mkdir -p "$dest/repository"
corpus_take "$src" "$dest/repository" LICENCE README.md "$spec"
digest="$(corpus_tree_digest "$dest/repository")"
[[ "$digest" = "$want_digest" ]] || die "the vendored files hash to $digest, $corpus_matrix pins $want_digest"
files="$(corpus_file_count "$dest/repository")"
spec_sha="$(corpus_sha256 "$dest/repository/$spec")"
fetched="$(corpus_fetched)"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: Berlin Group NextGenPSD2 XS2A Framework OpenAPI 1.3.16

Vendored verbatim by \`scripts/vendor/berlin-group.sh\`. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://gitlab.com/$repo>, "NextGenPSD2 OpenAPI Specifications",
  the repository <https://berlin-group.org/standards/open-banking-nextgenpsd2/>
  links
- Pin: commit \`$commit\` ($committed, "$title")
- Edition: \`$spec\`, \`info.version\` $version (the newest Core PSD2
  Compliancy release; README: "NextGenPSD2 Implementation Guidelines 1.3.16,
  27 Nov 2025")
- Archive sha256 (GitLab's tarball of the commit, when fetched): \`$archive_sha\`
- Fetched: $fetched
- Mode: vendored
- Files: $files (\`LICENCE\`, \`README.md\` and the Core OpenAPI document,
  at their upstream paths under \`repository/\`); the OpenAPI document's
  sha256 is \`$spec_sha\`
- Repository tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`repository/\`): \`$digest\`
- Licence: the README's "Licence Notice", quoted as read: "Any OpenAPI
  files offered on this page are bound by “Creative Commons Attribution 4.0
  International Public License” and are allowed to be changed. However,
  please note that the normative reference still is the Implementation
  Guidelines document." The framework documents are under the repository's
  \`LICENCE\`, Creative Commons Attribution-NoDerivatives 4.0 International.
  The OpenAPI document also declares \`info.license\` "Creative Commons
  Attribution 4.0 International Public License"
  (<https://creativecommons.org/licenses/by/4.0/>). This file is the
  attribution: NextGenPSD2 XS2A Framework OpenAPI $version by The Berlin
  Group, licensed CC BY 4.0, vendored unchanged.

The normative reference is the Implementation Guidelines document (a PDF
on berlin-group.org), which is not in this repository and is not vendored
here; cite the OpenAPI document for message shapes only.

## Refresh

1. Read <https://gitlab.com/$repo> for a newer Core release.
2. Move the "Berlin Group NextGenPSD2 source" row of docs/VERSIONS.md to the
   new commit and digest, and the file name in the script.
3. Run \`scripts/vendor/berlin-group.sh\` and \`scripts/checks/versions.sh\`.
PROV
say "$files files, digest $digest"
