#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/ietf-drafts.sh
#
# Vendors IETF Internet-Drafts into docs/specs/ietf-drafts/, one text file
# each, from the IETF archive. Every `Internet-Draft <name>-<rev>` row of
# docs/VERSIONS.md pins the sha256 of that revision's text, which the script
# verifies. The archive never changes a published revision; a new revision is
# a new file and a new row. Each text must name BCP 78, under which the IETF
# Trust allows it to be redistributed whole.
#
# Usage:
#   scripts/vendor/ietf-drafts.sh          fetch and stamp
#   scripts/vendor/ietf-drafts.sh --check  fetch nothing; hash every text
#                                          against its row
#
# Requires: curl, shasum.
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/ietf-drafts"
archive="https://www.ietf.org/archive/id"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    count=0
    named=""
    while IFS= read -r item; do
      draft="${item#Internet-Draft }"
      want="$(corpus_pin_sha256 "$(corpus_pin_cell "$item")")"
      named="${named}$draft.txt"$'\n'
      count=$((count + 1))
      if [[ ! -f "$dest/$draft.txt" ]]; then
        corpus_fail "$dest/$draft.txt is missing"
        continue
      fi
      got="$(corpus_sha256 "$dest/$draft.txt")"
      [[ "$got" = "$want" ]] || corpus_fail "$dest/$draft.txt hashes to $got, $corpus_matrix pins $want"
      grep -F "| $draft |" "$dest/PROVENANCE.md" | grep -F "\`$want\`" >/dev/null ||
        corpus_fail "$dest/PROVENANCE.md does not record $draft at $want"
    done < <(corpus_pin_items "Internet-Draft ")
    [[ "$count" -gt 0 ]] || corpus_fail "$corpus_matrix has no Internet-Draft row"
    for path in "$dest"/*; do
      base="${path##*/}"
      [[ "$base" = "PROVENANCE.md" ]] && continue
      grep -qxF "$base" <<< "$named" || corpus_fail "$dest/$base is not pinned in $corpus_matrix"
    done
    corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
    corpus_check_done "$count Internet-Drafts at their checksums"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/ietf-drafts.sh [--check]" ;;
esac

corpus_require curl shasum

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

declare -a rows=()
count=0
while IFS= read -r item; do
  draft="${item#Internet-Draft }"
  grep -qE '^draft-[a-z0-9-]+-[0-9]{2}$' <<< "$draft" || die "the row '$item' names no draft revision"
  want="$(corpus_pin_sha256 "$(corpus_pin_cell "$item")")"
  say "$draft"
  corpus_download "$archive/$draft.txt" "$tmp/$draft.txt" || die "download of $draft failed"
  got="$(corpus_sha256 "$tmp/$draft.txt")"
  [[ "$got" = "$want" ]] || die "$draft hashes to $got, the pin records $want"
  grep -qF "BCP 78" "$tmp/$draft.txt" || die "$draft does not name BCP 78; read its terms"
  rows+=("| $draft | \`$got\` |")
  count=$((count + 1))
done < <(corpus_pin_items "Internet-Draft ")
[[ "$count" -gt 0 ]] || die "$corpus_matrix has no Internet-Draft row"

rm -rf "$dest"
mkdir -p "$dest"
cp "$tmp"/draft-*.txt "$dest/"
fetched="$(corpus_fetched)"
digest="$(corpus_tree_digest "$dest")"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: IETF Internet-Drafts

Vendored verbatim by \`scripts/vendor/ietf-drafts.sh\` from the IETF archive
(<$archive/>), the text form of each revision as submitted. Never edit a
file here: change the pin in docs/VERSIONS.md and re-run the script.

An Internet-Draft is a work in progress, not a standard; OpenCash cites the
revision a standard it implements names (the Model Context Protocol
2026-07-28 cites \`draft-ietf-oauth-v2-1-13\` and
\`draft-ietf-oauth-client-id-metadata-document-00\`) and keeps the newest
revision beside it to read what changed.

- Fetched: $fetched
- Files: $count
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`
- Licence: each draft states "This Internet-Draft is submitted in full
  conformance with the provisions of BCP 78 and BCP 79" and is "subject to
  BCP 78 and the IETF Trust's Legal Provisions Relating to IETF Documents
  (https://trustee.ietf.org/license-info) in effect on the date of
  publication of this document". Section 3.c.i of the Trust Legal
  Provisions 5.0 (<https://trustee.ietf.org/documents/trust-legal-provisions/tlp-5/>)
  grants the right "to copy, publish, display and distribute IETF
  Contributions and IETF Documents in full and without modification".
  Each file here is the whole document, unmodified, with every legend and
  notice it carries.

| Document | sha256 |
|---|---|
$(printf '%s\n' "${rows[@]}")

## Refresh

1. Add an \`Internet-Draft <name>-<rev>\` row to docs/VERSIONS.md with the
   sha256 of <$archive/name-rev.txt>.
2. Run \`scripts/vendor/ietf-drafts.sh\` and \`scripts/checks/versions.sh\`.
PROV

say "$count Internet-Drafts, tree digest $digest"
