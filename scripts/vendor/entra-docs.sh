#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/entra-docs.sh
#
# Vendors the Microsoft identity platform pages that define the claims of an
# Entra ID token OpenCash reads (the ID token claims reference and the
# optional claims reference, which defines `xms_edov`) into
# docs/specs/entra-docs/, verbatim from the MicrosoftDocs/entra-docs commit
# the "Microsoft Entra documentation source" row of docs/VERSIONS.md pins.
#
# Usage:
#   scripts/vendor/entra-docs.sh          fetch and stamp
#   scripts/vendor/entra-docs.sh --check  fetch nothing; hash the tree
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

dest="docs/specs/entra-docs"
paths=(
  LICENSE
  docs/identity-platform/id-token-claims-reference.md
  docs/identity-platform/optional-claims-reference.md
)

pin="$(corpus_pin_cell "Microsoft Entra documentation source")"
repo="$(corpus_pin_repo "$pin")"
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
  *) die "usage: scripts/vendor/entra-docs.sh [--check]" ;;
esac

corpus_require curl shasum jq awk

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

committed="$(corpus_commit_date "$repo" "$commit")"
[[ -n "$committed" ]] || die "cannot read the date of $commit"
for path in "${paths[@]}"; do
  mkdir -p "$tmp/tree/$(dirname "$path")"
  say "$path"
  corpus_download "https://raw.githubusercontent.com/$repo/$commit/$path" "$tmp/tree/$path" ||
    die "download of $path at $commit failed"
done
grep -qF "MIT License" "$tmp/tree/LICENSE" ||
  die "the LICENSE is no longer MIT; read it and record the new terms"
# shellcheck disable=SC2016 # the backticks are Markdown, not a substitution
grep -qF '| `xms_edov` |' "$tmp/tree/docs/identity-platform/optional-claims-reference.md" ||
  die "the optional claims reference no longer defines xms_edov; read the change against src/models/issuer.rs"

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

# Provenance: Microsoft identity platform token claims (Entra ID)

Vendored verbatim by \`scripts/vendor/entra-docs.sh\`. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/$repo>, published at
  <https://learn.microsoft.com/entra/identity-platform/>
- Pin: commit \`$commit\` (committed $committed)
- Fetched: $fetched
- Licence: MIT, the repository's \`LICENSE\`, vendored beside this file
  ("Copyright (c) Microsoft Corporation."). The files are unmodified.
- Layout: the upstream paths, unchanged
- Files: $files
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`

## What is here

The pages docs/ARCHITECTURE.md 4.4 and \`src/models/issuer.rs\` cite for the
claims of an Entra ID token, \`xms_edov\` among them:

$listing

## Refresh

1. Move the "Microsoft Entra documentation source" row of docs/VERSIONS.md
   to a newer commit of the default branch
   (\`gh api "repos/$repo/commits?path=docs/identity-platform/optional-claims-reference.md&per_page=1"\`).
2. Run \`scripts/vendor/entra-docs.sh\`, read the diff against the
   citations, and run \`scripts/checks/versions.sh\`.
PROV

say "$files files, tree digest $digest"
