#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/clamav-docs.sh
#
# Vendors the ClamAV documentation the upload scan cites into
# docs/specs/clamav-docs/, verbatim: the clamd, clamd.conf, clamdscan and
# freshclam.conf manual pages with the licence from the release tag the "ClamAV source" row
# of docs/VERSIONS.md pins (the version Ubuntu 26.04 ships), and the clamd
# protocol page of the user manual from the commit the "ClamAV documentation
# source" row pins. Each repository keeps its own folder and its upstream paths.
#
# Usage:
#   scripts/vendor/clamav-docs.sh          fetch and stamp
#   scripts/vendor/clamav-docs.sh --check  fetch nothing; hash the tree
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

dest="docs/specs/clamav-docs"
source_paths=(
  COPYING.txt
  docs/man/clamd.8.in
  docs/man/clamd.conf.5.in
  docs/man/clamdscan.1.in
  docs/man/freshclam.conf.5.in
)
manual_paths=(
  README.md
  src/manual/Usage/ClamdProtocol.md
)

source_pin="$(corpus_pin_cell "ClamAV source")"
source_repo="$(corpus_pin_repo "$source_pin")"
source_tag="$(corpus_pin_field tag "$source_pin")"
source_commit="$(corpus_pin_commit "$source_pin")"
manual_pin="$(corpus_pin_cell "ClamAV documentation source")"
manual_repo="$(corpus_pin_repo "$manual_pin")"
manual_commit="$(corpus_pin_commit "$manual_pin")"
total=$((${#source_paths[@]} + ${#manual_paths[@]}))

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    corpus_check_pin "$dest/PROVENANCE.md" "Pin of the source" "commit $source_commit"
    corpus_check_pin "$dest/PROVENANCE.md" "Pin of the manual" "commit $manual_commit"
    corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
    got="$(corpus_file_count "$dest")"
    [[ "$got" = "$total" ]] || corpus_fail "$dest holds $got files, the script lists $total"
    for path in "${source_paths[@]}"; do
      [[ -f "$dest/clamav/$path" ]] || corpus_fail "$dest/clamav/$path is missing"
    done
    for path in "${manual_paths[@]}"; do
      [[ -f "$dest/clamav-documentation/$path" ]] || corpus_fail "$dest/clamav-documentation/$path is missing"
    done
    corpus_check_done "$dest at $source_commit and $manual_commit, tree at its digest"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/clamav-docs.sh [--check]" ;;
esac

corpus_require curl shasum jq awk

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

[[ "$(corpus_resolve_tag "$source_repo" "$source_tag")" = "$source_commit" ]] ||
  die "$source_repo tag $source_tag no longer names $source_commit"
source_date="$(corpus_commit_date "$source_repo" "$source_commit")"
manual_date="$(corpus_commit_date "$manual_repo" "$manual_commit")"
[[ -n "$source_date" && -n "$manual_date" ]] || die "cannot read the dates of the pinned commits"

# fetch REPO COMMIT FOLDER PATH...: each path at the commit into the folder of the scratch tree.
fetch() {
  local repo="$1" commit="$2" folder="$3" path
  shift 3
  for path in "$@"; do
    mkdir -p "$tmp/tree/$folder/$(dirname "$path")"
    say "$folder/$path"
    corpus_download "https://raw.githubusercontent.com/$repo/$commit/$path" "$tmp/tree/$folder/$path" ||
      die "download of $path at $commit failed"
  done
}
fetch "$source_repo" "$source_commit" clamav "${source_paths[@]}"
fetch "$manual_repo" "$manual_commit" clamav-documentation "${manual_paths[@]}"
grep -qF "Version 2, June 1991" "$tmp/tree/clamav/COPYING.txt" ||
  die "the ClamAV licence is no longer the GPL version 2; read it and record the new terms"
grep -qF "This document is distributed under the terms of the GNU General Public License v2." \
  "$tmp/tree/clamav-documentation/README.md" ||
  die "the manual's licence statement changed; read it and record the new terms"

rm -rf "$dest"
mv "$tmp/tree" "$dest"

files="$(corpus_file_count "$dest")"
digest="$(corpus_tree_digest "$dest")"
fetched="$(corpus_fetched)"
# shellcheck disable=SC2016 # the backticks are Markdown, not a substitution
listing="$(printf -- '- `clamav/%s`\n' "${source_paths[@]}")
$(printf -- '- `clamav-documentation/%s`\n' "${manual_paths[@]}")"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: ClamAV documentation (clamd, its protocol and freshclam)

Vendored verbatim by \`scripts/vendor/clamav-docs.sh\`. Never edit a file
here: change the pins in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/$source_repo> and <https://github.com/$manual_repo>,
  published at <https://docs.clamav.net/>
- Pin of the source: tag \`$source_tag\`, commit \`$source_commit\` (committed $source_date),
  the release Ubuntu 26.04 ships
- Pin of the manual: commit \`$manual_commit\` (committed $manual_date)
- Fetched: $fetched
- Licence: GNU General Public License version 2. The manual pages are part
  of ClamAV, whose \`README.md\` says "ClamAV is licensed for public/open
  source use under the GNU General Public License, Version 2 (GPLv2)", with
  \`COPYING.txt\` vendored beside them; the manual's \`README.md\`, vendored
  beside its page, says "This document is distributed under the terms of the
  GNU General Public License v2" and names version 2 "or (at your option)
  any later version". The files are unmodified.
- Layout: \`clamav/\` and \`clamav-documentation/\`, each with the upstream paths
- Files: $files
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`

## What is here

The pages \`docs/ARCHITECTURE.md\` 4.10, \`src/scan.rs\` and
\`deploy/hetzner/\` cite:

$listing

## Refresh

1. When Ubuntu ships a new ClamAV release, move the "ClamAV source" row of
   docs/VERSIONS.md to its tag and commit
   (\`gh api repos/$source_repo/git/ref/tags/<tag>\`), and the "ClamAV
   documentation source" row to the newest commit of the manual.
2. Run \`scripts/vendor/clamav-docs.sh\`, read the diff against the
   citations, and run \`scripts/checks/versions.sh\`.
PROV

say "$files files, tree digest $digest"
