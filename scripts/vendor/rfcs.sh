#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/rfcs.sh
#
# Vendors the IETF RFCs into docs/specs/rfc/, one text file each, from the
# RFC Editor. Every `RFC NNNN` row of docs/VERSIONS.md pins the sha256 of the
# published text, which the script verifies. The RFC Editor's metadata for
# each is read too, and an RFC it reports obsoleted refuses the run, because
# a pin on an obsoleted document is a defect. Each text must name BCP 78 (or,
# before it, the Internet Society's copy permission), under which the IETF Trust allows it to be redistributed whole, and the
# PROVENANCE.md sorts the RFCs by the licence terms in force when each was
# published (the IETF Trust Legal Provisions 5.0 or 4.0, or BCP 78 as it
# stood for a document from before 2009).
#
# Usage:
#   scripts/vendor/rfcs.sh          fetch and stamp
#   scripts/vendor/rfcs.sh --check  fetch nothing; hash every text against
#                                   its row
#
# Requires: curl, shasum, jq.
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/rfc"
editor="https://www.rfc-editor.org/rfc"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    count=0
    named=""
    while IFS= read -r item; do
      number="${item#RFC }"
      want="$(corpus_pin_sha256 "$(corpus_pin_cell "$item")")"
      named="${named}rfc$number.txt"$'\n'
      count=$((count + 1))
      if [[ ! -f "$dest/rfc$number.txt" ]]; then
        corpus_fail "$dest/rfc$number.txt is missing"
        continue
      fi
      got="$(corpus_sha256 "$dest/rfc$number.txt")"
      [[ "$got" = "$want" ]] || corpus_fail "$dest/rfc$number.txt hashes to $got, $corpus_matrix pins $want"
      grep -F "| RFC $number |" "$dest/PROVENANCE.md" | grep -F "\`$want\`" >/dev/null ||
        corpus_fail "$dest/PROVENANCE.md does not record RFC $number at $want"
    done < <(corpus_pin_items "RFC ")
    [[ "$count" -gt 0 ]] || corpus_fail "$corpus_matrix has no RFC row"
    for path in "$dest"/*; do
      base="${path##*/}"
      [[ "$base" = "PROVENANCE.md" ]] && continue
      grep -qxF "$base" <<< "$named" || corpus_fail "$dest/$base is not pinned in $corpus_matrix"
    done
    corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
    corpus_check_done "$count RFCs at their checksums"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/rfcs.sh [--check]" ;;
esac

corpus_require curl shasum jq

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

declare -a rows=() tlp5=() tlp4=() tlp2009=() preexisting=()
count=0
while IFS= read -r item; do
  number="${item#RFC }"
  grep -qE '^[0-9]+$' <<< "$number" || die "the row '$item' names no RFC number"
  want="$(corpus_pin_sha256 "$(corpus_pin_cell "$item")")"
  say "RFC $number"
  corpus_download "$editor/rfc$number.txt" "$tmp/rfc$number.txt" || die "download of RFC $number failed"
  got="$(corpus_sha256 "$tmp/rfc$number.txt")"
  [[ "$got" = "$want" ]] || die "RFC $number hashes to $got, the pin records $want"
  corpus_download "$editor/rfc$number.json" "$tmp/rfc$number.json" || die "download of the RFC $number metadata failed"
  title="$(jq -r '.title // empty' "$tmp/rfc$number.json")"
  published="$(jq -r '.pub_date // empty' "$tmp/rfc$number.json")"
  status="$(jq -r '.status // empty' "$tmp/rfc$number.json")"
  obsoleted="$(jq -r '(.obsoleted_by // []) | join(", ")' "$tmp/rfc$number.json")"
  updated="$(jq -r '(.updated_by // []) | join(", ")' "$tmp/rfc$number.json")"
  [[ -n "$title" ]] && [[ -n "$published" ]] && [[ -n "$status" ]] || die "the RFC $number metadata is incomplete"
  [[ -z "$obsoleted" ]] || die "RFC $number is obsoleted by $obsoleted; move the pin"
  # An RFC from before BCP 78 (2003) carries the Internet Society's Full
  # Copyright Statement, which allows copies of the whole document.
  grep -qF "BCP 78" "$tmp/rfc$number.txt" || grep -qF "may be copied and furnished to" "$tmp/rfc$number.txt" || die "RFC $number names neither BCP 78 nor the Internet Society's copy permission; read its terms"
  # The Trust Legal Provisions in force on the publication date: 5.0 from
  # 2015-03-25, 4.0 from 2009-12-28; before 2008-11-10, BCP 78 as it then
  # stood.
  # A month that straddles a boundary is classified by hand. TLP 2.0 (from
  # 2009-02-15) and TLP 3.0 (from 2009-09-12) grant the same copy right in
  # section 3.c.i, so an RFC from March to November 2009 is under one of them.
  year="${published##* }"
  case "$published" in
    "March 2009" | "April 2009" | "May 2009" | "June 2009" | "July 2009" | "August 2009" | "September 2009" | "October 2009" | "November 2009") ;;
    "March 2015" | "November 2008" | "December 2008" | *" 2009") die "RFC $number ($published) straddles a licence boundary; classify it by hand" ;;
  esac
  if [[ "$year" = "2009" ]]; then
    tlp2009+=("RFC $number")
  elif [[ "$year" -ge 2015 ]] && [[ "$published" != "January 2015" ]] && [[ "$published" != "February 2015" ]]; then
    tlp5+=("RFC $number")
  elif [[ "$year" -ge 2010 ]]; then
    tlp4+=("RFC $number")
  else
    preexisting+=("RFC $number")
  fi
  rows+=("| RFC $number | $title | $published | $status | ${updated:-none} | \`$got\` |")
  count=$((count + 1))
done < <(corpus_pin_items "RFC ")
[[ "$count" -gt 0 ]] || die "$corpus_matrix has no RFC row"

rm -rf "$dest"
mkdir -p "$dest"
cp "$tmp"/rfc*.txt "$dest/"
fetched="$(corpus_fetched)"
digest="$(corpus_tree_digest "$dest")"
# "RFC a, RFC b and RFC c", or "none".
listed() {
  local -a items=("$@")
  case "${#items[@]}" in
    0) printf 'none' ;;
    1) printf '%s' "${items[0]}" ;;
    *) printf '%s and %s' "$(printf '%s, ' "${items[@]:0:${#items[@]}-1}" | sed 's/, $//')" "${items[${#items[@]}-1]}" ;;
  esac
}

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: the IETF RFCs

Vendored verbatim by \`scripts/vendor/rfcs.sh\` from the RFC Editor
(<$editor/>), the text form of each, as published. Never edit a file here:
change the pin in docs/VERSIONS.md and re-run the script.

- Fetched: $fetched
- Files: $count
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`
- Licence: an RFC published from 2009-12-28 is "Copyright (c) <year> IETF
  Trust and the persons identified as the document authors. All rights
  reserved." and "subject to BCP 78 and the IETF Trust's Legal Provisions
  Relating to IETF Documents (https://trustee.ietf.org/license-info) in
  effect on the date of publication of this document", as its Copyright
  Notice states. Section 3.c.i of the Trust Legal Provisions grants "to each
  person who wishes to exercise such rights, to the greatest extent that it
  is permitted to do so, a non-exclusive, royalty-free, worldwide right and
  license under all copyrights and rights of authors: i. to copy, publish,
  display and distribute IETF Contributions and IETF Documents in full and
  without modification". $(listed ${tlp5[@]+"${tlp5[@]}"}), published from
  2015-03-25, fall under TLP 5.0
  (<https://trustee.ietf.org/documents/trust-legal-provisions/tlp-5/>);
  $(listed ${tlp4[@]+"${tlp4[@]}"}), published before, under TLP 4.0, effective
  2009-12-28 (<https://trustee.ietf.org/license-info/IETF-TLP-4.htm>), whose
  section 3.c.i grants the same in the same words.
  $(listed ${tlp2009[@]+"${tlp2009[@]}"}), published from March to November
  2009, fall under TLP 2.0, effective 2009-02-15
  (<https://trustee.ietf.org/license-info/IETF-TLP-2.htm>), or TLP 3.0,
  effective 2009-09-12 (<https://trustee.ietf.org/license-info/IETF-TLP-3.htm>);
  section 3.c.i of both grants the same in the same words.
  $(listed ${preexisting[@]+"${preexisting[@]}"}), published before 2008-11-10, carry "Copyright (C) The Internet
  Society" (or "The IETF Trust (2008)") and are "subject to the rights,
  licenses and restrictions contained in BCP 78", as their Full Copyright
  Statement says (one from before BCP 78 instead says it "may be copied and
  furnished to others" provided the notice stays and the document is not
  modified); TLP 5.0 section 2.c keeps such "Pre-Existing IETF
  Documents" under the policy in effect when they were published, and the
  IETF Trust's FAQ (<https://trustee.ietf.org/about/faq/>, "Am I allowed to
  reproduce whole RFCs?") answers "Yes. Since the beginning of the RFC
  series, reproduction of whole RFCs (including translation into a language
  other than English) has been allowed and encouraged. The IETF Trust and
  the RFC Editor place no restrictions on this." Each file here is the whole
  document, unmodified, with every legend and notice it carries.

| Document | Title | Published | Status | Updated by | sha256 |
|---|---|---|---|---|---|
$(printf '%s\n' "${rows[@]}")

An "Updated by" entry names an RFC that changes the document without
replacing it. Only the documents of the table are vendored; an update a
citation needs is added as its own row.

## Refresh

1. Add or change the \`RFC NNNN\` row of docs/VERSIONS.md with the sha256 of
   <$editor/rfcNNNN.txt>.
2. Run \`scripts/vendor/rfcs.sh\` and \`scripts/checks/versions.sh\`.
PROV

say "$count RFCs, tree digest $digest"
