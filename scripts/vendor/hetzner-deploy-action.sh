#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/hetzner-deploy-action.sh
#
# Vendors the README, action.yml, deploy.sh and LICENSE of the deploy action
# .github/workflows/deploy.yml uses into docs/specs/hetzner-deploy-action/,
# verbatim from the commit the "hetzner-deploy-action source" row of
# docs/VERSIONS.md pins, the commit the workflow pins.
#
# Usage:
#   scripts/vendor/hetzner-deploy-action.sh          fetch and stamp
#   scripts/vendor/hetzner-deploy-action.sh --check  fetch nothing; hash the tree
#
# Requires: curl, shasum, jq, awk.
#
# No specification governs this file: our own design (the vendoring rule of
# .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/hetzner-deploy-action"
paths=(
  LICENSE
  README.md
  action.yml
  deploy.sh
)

pin="$(corpus_pin_cell "hetzner-deploy-action source")"
repo="$(corpus_pin_repo "$pin")"
tag="$(corpus_pin_field tag "$pin")"
commit="$(corpus_pin_commit "$pin")"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    corpus_check_pin "$dest/PROVENANCE.md" Pin "commit $commit"
    corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
    got="$(corpus_file_count "$dest")"
    [[ "$got" = "${#paths[@]}" ]] || corpus_fail "$dest holds $got files, the script lists ${#paths[@]}"
    for path in "${paths[@]}"; do
      [[ -f "$dest/$path" ]] || corpus_fail "$dest/$path is missing"
    done
    grep -qF "$repo@$commit # $tag" .github/workflows/deploy.yml ||
      corpus_fail ".github/workflows/deploy.yml does not pin $repo@$commit # $tag"
    corpus_check_done "$dest at $commit, tree at its digest"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/hetzner-deploy-action.sh [--check]" ;;
esac

corpus_require curl shasum jq awk

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

[[ "$(corpus_resolve_tag "$repo" "$tag")" = "$commit" ]] || die "$repo tag $tag no longer names $commit"
committed="$(corpus_commit_date "$repo" "$commit")"
[[ -n "$committed" ]] || die "cannot read the date of $commit"
for path in "${paths[@]}"; do
  mkdir -p "$tmp/tree/$(dirname "$path")"
  say "$path"
  corpus_download "https://raw.githubusercontent.com/$repo/$commit/$path" "$tmp/tree/$path" ||
    die "download of $path at $commit failed"
done
if ! grep -qF "Apache License" "$tmp/tree/LICENSE" || ! grep -qF "Version 2.0, January 2004" "$tmp/tree/LICENSE"; then
  die "the LICENSE is no longer Apache 2.0; read it and record the new terms"
fi

rm -rf "$dest"
mv "$tmp/tree" "$dest"

files="$(corpus_file_count "$dest")"
digest="$(corpus_tree_digest "$dest")"
fetched="$(corpus_fetched)"
# shellcheck disable=SC2016 # the backticks are Markdown, not a substitution
listing="$(printf -- '- `%s`\n' "${paths[@]}")"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: hetzner-deploy-action

Vendored verbatim by \`scripts/vendor/hetzner-deploy-action.sh\`. Never edit
a file here: change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/$repo>
- Pin: tag \`$tag\`, commit \`$commit\` (committed $committed), the commit
  \`.github/workflows/deploy.yml\` uses
- Fetched: $fetched
- Licence: Apache License 2.0, the repository's \`LICENSE\`, vendored beside
  this file. The files are unmodified.
- Layout: the upstream paths, unchanged
- Files: $files
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`

## What is here

The inputs, the restricted-command path and the verification that
\`.github/workflows/deploy.yml\` and \`deploy/hetzner/README.md\` rely on:

$listing

## Refresh

1. When Dependabot moves the action in \`.github/workflows/deploy.yml\`, move
   the "hetzner-deploy-action source" row of docs/VERSIONS.md to the same tag
   and commit (\`gh api repos/$repo/git/ref/tags/<tag>\`, dereferenced).
2. Run \`scripts/vendor/hetzner-deploy-action.sh\`, read the diff against the
   workflow, and run \`scripts/checks/versions.sh\`.
PROV

say "$files files, tree digest $digest"
