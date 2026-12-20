#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/peppol-bis-billing.sh
#
# Fetches Peppol BIS Billing 3.0 at the release the "Peppol BIS Billing 3.0
# sources" row of docs/VERSIONS.md pins, cache only
# (.claude/rules/vendored-inputs.md): the specification states "This Peppol
# BIS document may not be modified, re-distribute, sold or repackaged in any
# other way without the prior consent of OpenPeppol AISBL", and the
# repository carries no licence, so the bytes land in the git-ignored
# .vendor-cache/peppol-bis-billing/ and only docs/specs/peppol-bis-billing/
# PROVENANCE.md is committed. Every URL names the pinned commit.
#
# Usage:
#   scripts/vendor/peppol-bis-billing.sh          fetch into .vendor-cache/ and stamp
#   scripts/vendor/peppol-bis-billing.sh --check  fetch nothing; check the provenance
#                                                 (and the cache, when present)
#
# Requires: curl, shasum, jq, awk.
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"
# shellcheck source=scripts/vendor/lib/cache-only.sh
# shellcheck disable=SC1091
. "$root/scripts/vendor/lib/cache-only.sh"

name="peppol-bis-billing"
pin="$(corpus_pin_cell "Peppol BIS Billing 3.0 sources")"
repo="$(corpus_pin_repo "$pin")"
tag="$(corpus_pin_field tag "$pin")"
commit="$(corpus_pin_commit "$pin")"
sha="$(corpus_pin_sha256 "$pin")"

paths=(
  guide/profile/introduction.adoc
  guide/profile/codes/invoice-specific.adoc
  guide/profile/codes/creditnote-specific.adoc
  guide/release-notes/v3.1.0.adoc
  rules/sch/CEN-EN16931-UBL.sch
  rules/sch/PEPPOL-EN16931-UBL.sch
  rules/snippets/base-example.xml
  rules/snippets/base-creditnote-correction.xml
  rules/snippets/vat-calc.xml
  structure/syntax/ubl-invoice.xml
  structure/syntax/ubl-creditnote.xml
  structure/syntax/part/monetary-totals.xml
  structure/syntax/part/tax-total.xml
  structure/syntax/part/supplier-party.xml
  structure/syntax/part/payment.xml
  structure/codelist/ISO4217_2015.xml
  structure/codelist/UNCL1001-cn.xml
  structure/codelist/UNCL1001-inv.xml
  structure/codelist/UNCL5305.xml
  structure/codelist/VATEX.xml
  structure/codelist/eas.xml
  structure/codelist/icd.xml
)

case "${1:-}" in
  --check)
    corpus_require shasum awk
    cache_check "$name" "$sha"
    corpus_check_pin "docs/specs/$name/PROVENANCE.md" Pin "commit $commit"
    corpus_check_done "Peppol BIS Billing 3.0 at $tag, cache only"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/peppol-bis-billing.sh [--check]" ;;
esac

corpus_require curl shasum jq awk

[[ "$(corpus_resolve_tag "$repo" "$tag")" = "$commit" ]] || die "$repo tag $tag no longer names $commit"
committed="$(corpus_commit_date "$repo" "$commit")"
[[ -n "$committed" ]] || die "cannot read the date of $commit"
fetched="$(corpus_fetched)"
for path in "${paths[@]}"; do
  cache_entry "$path" "https://raw.githubusercontent.com/$repo/$commit/$path"
done
cache_fetch "$name" "$sha"
grep -qF "may not be modified, re-distribute" ".vendor-cache/$name/guide/profile/introduction.adoc" ||
  die "the statement of copyright changed; read it and record the new terms"
files="$(cache_file_list "$name")"

mkdir -p "docs/specs/$name"
cat > "docs/specs/$name/PROVENANCE.md" << PROV
<!-- This file describes third-party material that is cache only: no copy
     of it is committed. It keeps its upstream licence. -->

# Provenance: Peppol BIS Billing 3.0

Fetched verbatim by \`scripts/vendor/peppol-bis-billing.sh\` into the
git-ignored \`.vendor-cache/$name/\`. Never commit a copy and never edit it.

- Source: <https://github.com/$repo>, the OpenPeppol repository that
  publishes the Peppol BIS Billing 3.0 specification (AsciiDoc), its
  Schematron, syntax bindings and code lists
- Pin: tag \`$tag\`, commit \`$commit\` (committed $committed)
- Fetched: $fetched
- Mode: cache
- Cache tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`.vendor-cache/$name/\`): \`$sha\`
- Licence: none granted. The repository states no licence, and the
  "Statement of copyright" in \`guide/profile/introduction.adoc\` reads:
  "This Peppol BIS document may not be modified, re-distribute, sold or
  repackaged in any other way without the prior consent of OpenPeppol
  AISBL." No copy is committed (mode \`cache\`).
- EN 16931: the same statement says "The copyright of CEN/EN 16931:2017 is
  owned by CEN and its members"; the standard is not vendored. Its business
  rules are cited through \`rules/sch/CEN-EN16931-UBL.sch\` here and through
  the Apache-licensed CEN/TC 434 Schematron vendored with SI-UBL 2.0
  (\`docs/specs/si-ubl/\`).

## Files

$files

## Refresh

1. When OpenPeppol publishes a release (\`gh api repos/$repo/releases\`),
   move the "Peppol BIS Billing 3.0 sources" row of docs/VERSIONS.md to its
   tag and commit, run the script, and take the digest it reports.
2. Read the release notes and the changed rules against the reader in
   \`crates/opencash-ubl\`, re-run, and run \`scripts/checks/versions.sh\`.
PROV
say "$name: $tag, digest $sha"
