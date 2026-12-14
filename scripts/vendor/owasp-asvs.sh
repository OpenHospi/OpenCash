#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/owasp-asvs.sh
#
# Vendors the OWASP Application Security Verification Standard into
# docs/specs/owasp-asvs/: the English Markdown sources of the 5.0 edition
# (5.0/en/, one file per chapter and appendix) and the repository's
# LICENSE.md, from OWASP/ASVS at the release commit the "OWASP ASVS source"
# row of docs/VERSIONS.md pins. scripts/checks/asvs-citations.sh reads the
# requirement ids from these files.
#
# Usage:
#   scripts/vendor/owasp-asvs.sh          fetch and stamp
#   scripts/vendor/owasp-asvs.sh --check  fetch nothing; check the tree
#                                         against its pin
#
# Requires: curl, tar, shasum, jq.
#
# No specification governs this file: our own design, ported from the SMART
# on openEHR launcher.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/owasp-asvs"

pin="$(corpus_pin_cell "OWASP ASVS source")"
repo="$(corpus_pin_repo "$pin")"
tag="$(corpus_pin_field tag "$pin")"
commit="$(corpus_pin_commit "$pin")"
[[ -n "$tag" ]] || die "the pin names no tag"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    corpus_check_pin "$dest/PROVENANCE.md" Pin "commit $commit"
    corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
    corpus_check_done "$dest at $commit, tree at its digest"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/owasp-asvs.sh [--check]" ;;
esac

corpus_require curl tar shasum jq

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

say "$repo tag $tag at $commit"
resolved="$(corpus_resolve_tag "$repo" "$tag")"
[[ "$resolved" = "$commit" ]] || die "tag $tag of $repo now names $resolved, the pin $commit"
committed="$(corpus_commit_date "$repo" "$commit")"
[[ -n "$committed" ]] || die "cannot read the date of $commit"
tree_root="$(corpus_fetch "$repo" "$commit" "$tmp")"
head -n1 "$tree_root/LICENSE.md" | grep -xF "Attribution-ShareAlike 4.0 International" >/dev/null ||
  die "the LICENSE.md is no longer CC BY-SA 4.0; read it and record the new terms"
grep -qF "Version 5.0.0" "$tree_root/5.0/en/0x01-Frontispiece.md" ||
  die "5.0/en/0x01-Frontispiece.md no longer names Version 5.0.0"
grep -qF "released under the [Creative Commons Attribution-ShareAlike 4.0 International License]" \
  "$tree_root/5.0/en/0x01-Frontispiece.md" ||
  die "5.0/en/0x01-Frontispiece.md no longer states CC BY-SA 4.0; read it and record the new terms"

rm -rf "$dest"
mkdir -p "$dest"
corpus_take "$tree_root" "$dest" LICENSE.md 5.0/en

files="$(corpus_file_count "$dest")"
digest="$(corpus_tree_digest "$dest")"
fetched="$(corpus_fetched)"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: OWASP Application Security Verification Standard 5.0.0

Vendored verbatim by \`scripts/vendor/owasp-asvs.sh\`. Never edit a file
here: change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/$repo>, published at
  <https://owasp.org/www-project-application-security-verification-standard/>
- Pin: commit \`$commit\` (tag \`$tag\`, $committed)
- Fetched: $fetched
- Licence: Creative Commons Attribution-ShareAlike 4.0 International, the
  repository's \`LICENSE.md\` file, vendored beside this file
  ("Attribution-ShareAlike 4.0 International"), which
  \`5.0/en/0x01-Frontispiece.md\` states for the standard itself: "This
  document is released under the Creative Commons Attribution-ShareAlike
  4.0 International License." This copy is
  unmodified; the attribution is this file: the material is the OWASP
  Foundation's ASVS project's, from the source above.
- Layout: the upstream paths, unchanged
- Files: $files
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`

## What is here

\`5.0/en/\` holds the Markdown sources of the English 5.0.0 edition, one file
per chapter: \`0x10-V1-Encoding-and-Sanitization.md\` to
\`0x26-V17-WebRTC.md\` carry the requirements, each a table row whose first
cell is the bold id \`<chapter>.<section>.<requirement>\` under a
\`## V<chapter>.<section>\` heading. The rendered PDF, the Word file and the
CSV, JSON and XML exports are not vendored.

## Refresh

1. Move the "OWASP ASVS source" row of docs/VERSIONS.md to the new release
   tag and its commit.
2. Run \`scripts/vendor/owasp-asvs.sh\`, read the diff against the
   citations that use it, and run \`scripts/checks/versions.sh\` and
   \`scripts/checks/asvs-citations.sh\`.
PROV

say "$files files, tree digest $digest"
