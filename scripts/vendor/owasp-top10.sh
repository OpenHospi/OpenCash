#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/owasp-top10.sh
#
# Vendors the OWASP Top 10:2025 and the OWASP API Security Top 10 2023 into
# docs/specs/owasp-top10/: the English Markdown text of each edition and the
# repository's LICENSE, from the commits the "OWASP Top 10 source" and "OWASP
# API Security Top 10 source" rows of docs/VERSIONS.md pin. Images are left
# out; the text cites by category id (A01, API1).
#
# Usage:
#   scripts/vendor/owasp-top10.sh          fetch the pinned commits and stamp
#   scripts/vendor/owasp-top10.sh --check  fetch nothing; check the tree
#                                          against PROVENANCE.md
#
# Requires: curl, tar, shasum, jq (the fetch); shasum and awk (the check).
#
# No specification governs this file: our own design (the vendoring rule of
# .claude/rules/vendored-inputs.md), with the helpers of
# scripts/vendor/lib/corpus.sh.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/owasp-top10"
# One line per edition: `row directory-in-the-repository`.
editions="OWASP Top 10 source|2025/docs/en
OWASP API Security Top 10 source|editions/2023/en"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    while IFS='|' read -r row _; do
      pin="$(corpus_pin_cell "$row")"
      corpus_check_pin "$dest/PROVENANCE.md" "${row% source}" "commit $(corpus_pin_commit "$pin")"
    done <<< "$editions"
    corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
    corpus_check_done "$dest at its pinned commits, tree at its digest"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/owasp-top10.sh [--check]" ;;
esac

corpus_require curl tar shasum jq

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

: > "$tmp/pins.md"
mkdir -p "$tmp/out"
while IFS='|' read -r row dir; do
  pin="$(corpus_pin_cell "$row")"
  repo="$(corpus_pin_repo "$pin")"
  commit="$(corpus_pin_commit "$pin")"
  say "$repo at $commit"
  committed="$(corpus_commit_date "$repo" "$commit")"
  [[ -n "$committed" ]] || die "cannot read the date of $commit"
  mkdir -p "$tmp/$commit"
  tree_root="$(corpus_fetch "$repo" "$commit" "$tmp/$commit")"
  grep -qF "Creative Commons Attribution-ShareAlike 4.0 International Public License" "$tree_root/LICENSE" ||
    die "the LICENSE of $repo is no longer CC BY-SA 4.0; read it and record the new terms"
  [[ -d "$tree_root/$dir" ]] || die "$repo has no $dir at $commit"
  mapfile -t texts < <(cd "$tree_root" && find "$dir" -maxdepth 1 -type f -name '*.md' | LC_ALL=C sort)
  [[ "${#texts[@]}" -gt 0 ]] || die "$repo has no Markdown under $dir"
  corpus_take "$tree_root" "$tmp/out/${repo##*/}" LICENSE "${texts[@]}"
  # shellcheck disable=SC2016 # the backticks are Markdown, not a substitution
  printf -- '- %s: <https://github.com/%s>, commit `%s` (committed %s), `%s/` (%s files) and `LICENSE`\n' \
    "${row% source}" "$repo" "$commit" "$committed" "$dir" "${#texts[@]}" >> "$tmp/pins.md"
done <<< "$editions"

rm -rf "$dest"
cp -R "$tmp/out" "$dest"
files="$(corpus_file_count "$dest")"
digest="$(corpus_tree_digest "$dest")"
fetched="$(corpus_fetched)"

# REUSE-IgnoreStart
cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: OWASP Top 10:2025 and API Security Top 10 2023

Vendored verbatim by \`scripts/vendor/owasp-top10.sh\`. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

$(cat "$tmp/pins.md")
- Fetched: $fetched
- Licence: Creative Commons Attribution-ShareAlike 4.0 International, each
  repository's \`LICENSE\`, vendored beside its text. Each edition's "About
  OWASP" page says it "is released under the Creative Commons Attribution
  Share-Alike 4.0 license". These copies are unmodified; the attribution is
  this file: the material is the OWASP Foundation's, from the sources above.
- Layout: \`<repository>/<upstream path>\`; the images are not vendored
- Files: $files
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`

## Refresh

1. Move a row of docs/VERSIONS.md to a newer commit of the repository's
   \`master\`, or to the next edition's directory in this script.
2. Run \`scripts/vendor/owasp-top10.sh\`, read the diff against the
   citations, and run \`scripts/checks/versions.sh\`.
PROV
# REUSE-IgnoreEnd

say "$files files, tree digest $digest"
