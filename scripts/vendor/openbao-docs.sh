#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/openbao-docs.sh
#
# Vendors the OpenBao documentation pages the key-service design cites (the
# Transit API, the audit devices, generate-root, token create, policies, the seal concepts, the
# seal configuration with its static and PKCS#11 seals, and the post-quantum
# RFC)
# into docs/specs/openbao-docs/, verbatim from the
# repository commit the "OpenBao documentation source" row of
# docs/VERSIONS.md pins: the commit of the release tag the OpenBao row of
# the toolchain table pins, so the docs match the server OpenCash runs. The
# files come one by one from raw.githubusercontent.com at that commit; the
# whole repository is too large to fetch for ten files.
#
# Usage:
#   scripts/vendor/openbao-docs.sh          fetch and stamp
#   scripts/vendor/openbao-docs.sh --check  fetch nothing; hash the tree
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

dest="docs/specs/openbao-docs"
paths=(
  LICENSE
  website/content/docs/api/secret/transit.mdx
  website/content/docs/audit/index.mdx
  website/content/docs/audit/file.mdx
  website/content/docs/commands/operator/generate-root.mdx
  website/content/docs/commands/token/create.mdx
  website/content/docs/concepts/policies.mdx
  website/content/docs/concepts/seal.mdx
  website/content/docs/configuration/seal/index.mdx
  website/content/docs/configuration/seal/static.mdx
  website/content/docs/configuration/seal/pkcs11.mdx
  website/content/community/rfcs/pqc.mdx
)

pin="$(corpus_pin_cell "OpenBao documentation source")"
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
    corpus_check_done "$dest at $commit, tree at its digest"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/openbao-docs.sh [--check]" ;;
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
grep -qxF "Mozilla Public License, version 2.0" "$tmp/tree/LICENSE" ||
  die "the LICENSE is no longer MPL 2.0; read it and record the new terms"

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

# Provenance: OpenBao documentation (audit, policies, seals and post-quantum)

Vendored verbatim by \`scripts/vendor/openbao-docs.sh\`. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/$repo>, published at <https://openbao.org/docs/>
- Pin: tag \`$tag\`, commit \`$commit\` (committed $committed), the release
  OpenCash runs
- Fetched: $fetched
- Licence: Mozilla Public License 2.0, the repository's \`LICENSE\`,
  vendored beside this file ("Copyright (c) 2015 HashiCorp, Inc.",
  "Mozilla Public License, version 2.0"). The files are unmodified.
- Layout: the upstream paths, unchanged
- Files: $files
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`

## What is here

The pages \`docs/ARCHITECTURE.md\` 4.1, \`docs/operations/openbao.md\` and
\`docs/research/tenant-data-protection.md\` cite:

$listing

## Refresh

1. When the OpenBao row of docs/VERSIONS.md moves to a new release, move
   the "OpenBao documentation source" row to that tag and its commit
   (\`gh api repos/$repo/git/ref/tags/<tag>\`).
2. Run \`scripts/vendor/openbao-docs.sh\`, read the diff against the
   citations, and run \`scripts/checks/versions.sh\`.
PROV

say "$files files, tree digest $digest"
