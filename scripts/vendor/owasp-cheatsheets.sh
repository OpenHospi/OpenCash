#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/owasp-cheatsheets.sh
#
# Vendors the OWASP Cheat Sheet Series sheets that bear on OpenCash into
# docs/specs/owasp-cheatsheets/: authentication and OIDC, authorisation and
# multi-tenancy, sessions and cookies, cryptography (at rest, keys, TLS and
# post-quantum), secrets, logging and the browser-facing headers, plus the
# repository's LICENSE.md, all from the one commit the "OWASP Cheat Sheet
# Series source" row of docs/VERSIONS.md pins. The series publishes no
# release or tag, so the pin is a master commit. The subset is the `sheets`
# list below; a sheet is added by adding it there, in the same change as the
# citation that needs it.
#
# Usage:
#   scripts/vendor/owasp-cheatsheets.sh          fetch and stamp
#   scripts/vendor/owasp-cheatsheets.sh --check  fetch nothing; check the
#                                                tree against its pin
#
# Requires: curl, tar, shasum, jq.
#
# No specification governs this file: our own design, after the
# owasp-cheatsheets.sh of eduLIMS, on the shared scripts/vendor/lib/corpus.sh.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/owasp-cheatsheets"

# The sheets OpenCash reads, by upstream file name under cheatsheets/.
sheets=(
  Access_Control_Cheat_Sheet.md
  Authentication_Cheat_Sheet.md
  Authorization_Cheat_Sheet.md
  Business_Logic_Security_Cheat_Sheet.md
  Content_Security_Policy_Cheat_Sheet.md
  Cookie_Theft_Mitigation_Cheat_Sheet.md
  Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.md
  Cryptographic_Storage_Cheat_Sheet.md
  Database_Security_Cheat_Sheet.md
  Error_Handling_Cheat_Sheet.md
  HTTP_Headers_Cheat_Sheet.md
  HTTP_Strict_Transport_Security_Cheat_Sheet.md
  Insecure_Direct_Object_Reference_Prevention_Cheat_Sheet.md
  JSON_Web_Token_Cheat_Sheet.md
  Key_Management_Cheat_Sheet.md
  Logging_Cheat_Sheet.md
  Logging_Vocabulary_Cheat_Sheet.md
  Mass_Assignment_Cheat_Sheet.md
  Multi_Tenant_Security_Cheat_Sheet.md
  OAuth2_Cheat_Sheet.md
  Post_Quantum_Cryptography_Cheat_Sheet.md
  Query_Parameterization_Cheat_Sheet.md
  Secrets_Management_Cheat_Sheet.md
  Session_Management_Cheat_Sheet.md
  TLS_Cipher_String_Cheat_Sheet.md
  Transaction_Authorization_Cheat_Sheet.md
  Transport_Layer_Security_Cheat_Sheet.md
  Unvalidated_Redirects_and_Forwards_Cheat_Sheet.md
  User_Privacy_Protection_Cheat_Sheet.md
)

pin="$(corpus_pin_cell "OWASP Cheat Sheet Series source")"
repo="$(corpus_pin_repo "$pin")"
commit="$(corpus_pin_commit "$pin")"

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    corpus_check_pin "$dest/PROVENANCE.md" Pin "commit $commit"
    corpus_check_tree "$dest" "$dest/PROVENANCE.md" "Tree digest"
    # The tree holds exactly the listed sheets and the licence, so a sheet
    # dropped from the list cannot linger.
    want="$((${#sheets[@]} + 1))"
    got="$(corpus_file_count "$dest")"
    [[ "$got" = "$want" ]] || corpus_fail "$dest holds $got files, the script lists $want"
    for sheet in "${sheets[@]}"; do
      [[ -f "$dest/cheatsheets/$sheet" ]] || corpus_fail "$dest/cheatsheets/$sheet is missing"
    done
    corpus_check_done "$dest at $commit, tree at its digest"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/owasp-cheatsheets.sh [--check]" ;;
esac

corpus_require curl tar shasum jq

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

say "$repo at $commit"
committed="$(corpus_commit_date "$repo" "$commit")"
[[ -n "$committed" ]] || die "cannot read the date of $commit"
tree_root="$(corpus_fetch "$repo" "$commit" "$tmp")"
grep -qxF "# Attribution-ShareAlike 4.0 International" "$tree_root/LICENSE.md" ||
  die "the LICENSE.md is no longer CC BY-SA 4.0; read it and record the new terms"
# REUSE-IgnoreStart
grep -qF "SPDX-License-Identifier: CC-BY-SA-4.0" "$tree_root/LICENSE.md" ||
# REUSE-IgnoreEnd
  die "the LICENSE.md no longer names CC-BY-SA-4.0; read it and record the new terms"

declare -a paths=(LICENSE.md)
for sheet in "${sheets[@]}"; do
  paths+=("cheatsheets/$sheet")
done

rm -rf "$dest"
mkdir -p "$dest"
corpus_take "$tree_root" "$dest" "${paths[@]}"

files="$(corpus_file_count "$dest")"
digest="$(corpus_tree_digest "$dest")"
fetched="$(corpus_fetched)"
# shellcheck disable=SC2016 # the backticks are Markdown, not a substitution
listing="$(printf -- '- `cheatsheets/%s`\n' "${sheets[@]}")"

# REUSE-IgnoreStart
cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: OWASP Cheat Sheet Series (the sheets OpenCash reads)

Vendored verbatim by \`scripts/vendor/owasp-cheatsheets.sh\`. Never edit a
file here: change the pin in docs/VERSIONS.md (or the sheet list in the
script) and re-run the script.

- Source: <https://github.com/$repo>, published at
  <https://cheatsheetseries.owasp.org/>
- Pin: commit \`$commit\` (the head of \`master\`, committed $committed;
  the series publishes no release or tag)
- Fetched: $fetched
- Licence: Creative Commons Attribution-ShareAlike 4.0 International, the
  repository's \`LICENSE.md\`, vendored beside this file ("Attribution-
  ShareAlike 4.0 International", "SPDX-License-Identifier: CC-BY-SA-4.0").
  This copy is unmodified; the attribution is this file: the material is
  the OWASP Foundation's Cheat Sheet Series project's, from the source
  above.
- Layout: the upstream paths, unchanged
- Files: $files
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`

## What is here

The sheets on authentication and OpenID Connect, authorisation and tenant
isolation, sessions and cookies, cryptographic storage, key management,
TLS and post-quantum cryptography, secrets, logging, privacy and the
browser-facing headers:

$listing

The other sheets of the series (language and framework specific, mobile,
AI and the rest) are not vendored.

## Refresh

1. Move the "OWASP Cheat Sheet Series source" row of docs/VERSIONS.md to
   the newest commit of \`master\`.
2. Run \`scripts/vendor/owasp-cheatsheets.sh\`, read the diff against the
   citations that use it, and run \`scripts/checks/versions.sh\`.
PROV
# REUSE-IgnoreEnd

say "$files files, tree digest $digest"
