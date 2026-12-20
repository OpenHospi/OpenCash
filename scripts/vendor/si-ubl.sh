#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/si-ubl.sh
#
# Vendors the SI-UBL 2.0 (NLCIUS) validation artefacts of the Peppol
# Autoriteit NL into docs/specs/si-ubl/, verbatim from the commit the
# "SI-UBL 2.0 validation" row of docs/VERSIONS.md pins: the Schematron of
# SI-UBL 2.0 with the CEN/TC 434 rules of EN 16931 it includes, the
# changelog, the README and both licences (MIT for the repository, Apache 2.0
# for the CEN/TC 434 Schematron). The XSLT the repository generates from the
# Schematron is left out: it is build output.
#
# Usage:
#   scripts/vendor/si-ubl.sh          fetch and stamp
#   scripts/vendor/si-ubl.sh --check  fetch nothing; hash the tree
#
# Requires: curl, shasum, jq, awk, tar.
#
# No specification governs this file: our own design (the vendoring rule of
# .claude/rules/vendored-inputs.md).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/si-ubl"
paths=(
  Changelog
  LICENSE.txt
  README.md
  schematron/si-ubl-2.0.sch
  schematron/si-ubl-2.0/si-ubl-2.0-nlcius.sch
  schematron/si-ubl-2.0/CenPC434/EN16931-UBL-validation.sch
  schematron/si-ubl-2.0/CenPC434/LICENSE.txt
  schematron/si-ubl-2.0/CenPC434/README
  schematron/si-ubl-2.0/CenPC434/UBL/EN16931-UBL-model.sch
  schematron/si-ubl-2.0/CenPC434/UBL/EN16931-UBL-syntax.sch
  schematron/si-ubl-2.0/CenPC434/abstract/EN16931-model.sch
  schematron/si-ubl-2.0/CenPC434/abstract/EN16931-syntax.sch
  schematron/si-ubl-2.0/CenPC434/codelist/EN16931-UBL-codes.sch
)

pin="$(corpus_pin_cell "SI-UBL 2.0 validation")"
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
  *) die "usage: scripts/vendor/si-ubl.sh [--check]" ;;
esac

corpus_require curl shasum jq awk tar

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

[[ "$(corpus_resolve_tag "$repo" "$tag")" = "$commit" ]] || die "$repo tag $tag no longer names $commit"
committed="$(corpus_commit_date "$repo" "$commit")"
[[ -n "$committed" ]] || die "cannot read the date of $commit"
src="$(corpus_fetch "$repo" "$commit" "$tmp")"
corpus_take "$src" "$tmp/out" "${paths[@]}"
grep -qF "MIT License" "$tmp/out/LICENSE.txt" ||
  die "LICENSE.txt is no longer the MIT licence; read it and record the new terms"
grep -qF "Licensed under the Apache License, Version 2.0" "$tmp/out/schematron/si-ubl-2.0/CenPC434/LICENSE.txt" ||
  die "the CEN/TC 434 LICENSE.txt is no longer Apache 2.0; read it and record the new terms"
version="$(awk '/^[[:space:]]*-[[:space:]]*Updated SI-UBL 2.0 \(NLCIUS\) to/ { print $NF; exit }' "$tmp/out/Changelog")"

rm -rf "$dest"
mv "$tmp/out" "$dest"

files="$(corpus_file_count "$dest")"
digest="$(corpus_tree_digest "$dest")"
fetched="$(corpus_fetched)"
# shellcheck disable=SC2016 # the backticks are Markdown, not a substitution
listing="$(printf -- '- `%s`\n' "${paths[@]}")"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: SI-UBL 2.0 (NLCIUS) validation artefacts

Vendored verbatim by \`scripts/vendor/si-ubl.sh\`. Never edit a file here:
change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/$repo>, the validation artefacts the Peppol
  Autoriteit NL (formerly Stichting Simplerinvoicing) publishes for SI-UBL 2.0,
  the Dutch Core Invoice Usage Specification (NLCIUS) of EN 16931 in UBL 2.1
- Pin: tag \`$tag\`, commit \`$commit\` (committed $committed); the
  Changelog names SI-UBL 2.0 (NLCIUS) ${version:-as the Changelog states}
- Fetched: $fetched
- Licence: the repository is MIT (\`LICENSE.txt\`, Copyright (c) 2017
  Stichting Simplerinvoicing); the CEN/TC 434 Schematron under
  \`schematron/si-ubl-2.0/CenPC434/\` is Apache License 2.0 (its own
  \`LICENSE.txt\`). Both are vendored beside the files, which are unmodified.
- EN 16931 itself: EN 16931-1:2017 is a CEN standard sold by the national
  standards bodies (NEN in the Netherlands) and is not vendored. OpenCash
  cites its business rules (BR-*, BR-CO-*, BR-S-*) through the CEN/TC 434
  Schematron here, whose \`abstract/EN16931-model.sch\` states each rule
  with its EN 16931 identifier and text, and through Peppol BIS Billing 3.0
  (\`docs/specs/peppol-bis-billing/PROVENANCE.md\`, cache only).
- Layout: the upstream paths, unchanged
- Files: $files
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`

## What is here

$listing

## Refresh

1. When the Peppol Autoriteit NL publishes a new release
   (\`gh api repos/$repo/releases\`), move the "SI-UBL 2.0 validation" row of
   docs/VERSIONS.md to its tag and commit (\`gh api
   repos/$repo/git/ref/tags/<tag>\`, dereferenced).
2. Run \`scripts/vendor/si-ubl.sh\`, read the diff of the rules against the
   reader in \`crates/opencash-ubl\`, and run \`scripts/checks/versions.sh\`.
PROV

say "$files files, tree digest $digest"
