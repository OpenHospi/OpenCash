#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/web-standards.sh
#
# Vendors the W3C Recommendations and IANA registries OpenCash cites into
# docs/specs/web-standards/: for every `Web standard <file>` row of
# docs/VERSIONS.md, the bytes its URL serves, verified against the row's
# sha256 and kept under that file name. A dated W3C URL never changes; an
# IANA registry or a licence page has no dated URL, so its sha256 is the pin
# and an edit fails the run until a person reads it and re-pins.
#
# Usage:
#   scripts/vendor/web-standards.sh          fetch every pinned file and stamp
#   scripts/vendor/web-standards.sh --check  fetch nothing; hash the files
#                                            against the rows
#
# Requires: curl, shasum, awk.
#
# No specification governs this file: our own design (the vendoring rule of
# .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/web-standards"
prefix="Web standard "

# One line per pinned file: `file url sha256`.
pins() {
  local item pin file url
  while IFS= read -r item; do
    file="${item#"$prefix"}"
    grep -qE '^[a-z0-9.-]+\.(html|xml)$' <<< "$file" || die "the '$item' row names no file"
    pin="$(corpus_pin_cell "$item")"
    url="$(awk '{ print $1; exit }' <<< "$pin")"
    grep -qE '^https://www\.(w3|iana)\.org/' <<< "$url" || die "the '$item' row names no w3.org or iana.org URL"
    printf '%s %s %s\n' "$file" "$url" "$(corpus_pin_sha256 "$pin")"
  done < <(corpus_pin_items "$prefix")
}

check() {
  local file url want got path listed
  corpus_check_provenance "$dest"
  listed="$(pins)"
  while read -r file url want; do
    if [[ ! -f "$dest/$file" ]]; then
      corpus_fail "$dest/$file is missing"
      continue
    fi
    got="$(corpus_sha256 "$dest/$file")"
    [[ "$got" = "$want" ]] || corpus_fail "$dest/$file hashes to $got, $corpus_matrix pins $want"
  done <<< "$listed"
  for path in "$dest"/*; do
    file="${path##*/}"
    [[ "$file" = "PROVENANCE.md" ]] && continue
    grep -qE "^$file " <<< "$listed" || corpus_fail "$path is not pinned in $corpus_matrix"
  done
  corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
}

fetch() {
  local file url want got
  : > "$tmp/files.md"
  mkdir -p "$tmp/out"
  while read -r file url want; do
    say "$url"
    corpus_download "$url" "$tmp/out/$file" || die "download of $url failed"
    got="$(corpus_sha256 "$tmp/out/$file")"
    [[ "$got" = "$want" ]] || die "$file hashes to $got, the pin records $want; the page changed, read it and re-pin"
    # shellcheck disable=SC2016 # the backticks are Markdown, not a command
    printf -- '- `%s` sha256 `%s`\n  <%s>\n' "$file" "$got" "$url" >> "$tmp/files.md"
  done <<< "$(pins)"

  rm -rf "$dest"
  cp -R "$tmp/out" "$dest"
  digest="$(corpus_tree_digest "$dest")"
  cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream terms, not the licence of this repository. -->

# Provenance: W3C Recommendations and IANA registries

Vendored verbatim by \`scripts/vendor/web-standards.sh\`. Never edit a file
here: change its \`Web standard ...\` row in docs/VERSIONS.md and re-run the
script.

- Fetched: $fetched
- Files: $(corpus_file_count "$dest")
- Tree digest: \`$digest\`
- Status: Web Authentication Level 3 is a W3C Recommendation of
  2026-08-25; XML 1.0 (Fifth Edition) a W3C Recommendation of 2008-11-26;
  the COSE registry is the IANA protocol registry as served on the fetch
  date.
- Licence, W3C: Web Authentication Level 3 links the W3C Software and
  Document License, vendored as \`w3c-software-and-document-license.html\`:
  "Permission to copy, modify, and distribute this work, with or without
  modification, for any purpose and without fee or royalty is hereby
  granted, provided that you include the following on ALL copies of the
  work or portions thereof, including modifications", first among them
  "The full text of this NOTICE in a location viewable to users of the
  redistributed or derivative work." XML 1.0 links the W3C document
  license, which now redirects to the W3C Document License (2023), vendored
  as \`w3c-document-license.html\`: "Permission to copy, and distribute the
  contents of this document ... in any medium for any purpose and without
  fee or royalty is hereby granted", with a link to the original, its
  copyright notice and its status. Both documents are unmodified and carry
  their own copyright notice; this file gives the link and the status.
- Licence, IANA: <https://www.iana.org/help/licensing-terms>, read on
  2026-12-16: the Protocol Registries "may be freely used by any party for
  any purpose", and IANA and the IETF "affirm that any applicable rights
  that they may have in the Protocol Registries are subject to the Creative
  Commons CC0 1.0 dedication."

## Files

PROV
  cat "$tmp/files.md" >> "$dest/PROVENANCE.md"
  cat >> "$dest/PROVENANCE.md" << 'PROV'

## Refresh

1. A newer W3C edition gets a new dated URL: move the row to it and read
   the change against the citations (`resources/js/passkey.ts`,
   `src/http/handlers/sign_in.rs` for WebAuthn).
2. An IANA registry or licence page that changed fails the run: read the
   change, then move the row's sha256.
3. Run `scripts/vendor/web-standards.sh` and `scripts/checks/versions.sh`.
PROV
  say "$(corpus_file_count "$dest") files vendored, tree digest $digest"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    check
    corpus_check_done "$dest at the files $corpus_matrix pins"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/web-standards.sh [--check]" ;;
esac

corpus_require curl shasum awk

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fetched="$(corpus_fetched)"

fetch
