#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/mcp-spec.sh
#
# Vendors the Model Context Protocol specification into docs/specs/mcp/: one
# dated revision's specification pages (base protocol, transports,
# authorization, server features), its security best practices, its schema
# (TypeScript source and JSON Schema) and the repository's LICENSE, from
# modelcontextprotocol/modelcontextprotocol at the release commit the "Model
# Context Protocol specification source" row of docs/VERSIONS.md pins.
#
# Usage:
#   scripts/vendor/mcp-spec.sh          fetch and stamp
#   scripts/vendor/mcp-spec.sh --check  fetch nothing; check the tree
#                                       against its pin
#
# Requires: curl, tar, shasum, jq.
#
# No specification governs this file: our own design.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

# shellcheck source=scripts/vendor/lib/corpus.sh
# shellcheck disable=SC1091 # shellcheck is not run with -x; the library is checked on its own
. "$root/scripts/vendor/lib/corpus.sh"

dest="docs/specs/mcp"

pin="$(corpus_pin_cell "Model Context Protocol specification source")"
repo="$(corpus_pin_repo "$pin")"
tag="$(corpus_pin_field tag "$pin")"
commit="$(corpus_pin_commit "$pin")"
[[ -n "$tag" ]] || die "the pin names no tag"
revision="$tag"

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
  *) die "usage: scripts/vendor/mcp-spec.sh [--check]" ;;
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
grep -qF "All new code and specification contributions to the project are licensed under Apache-2.0" "$tree_root/LICENSE" ||
  die "the LICENSE no longer states Apache-2.0 for the specification; read it and record the new terms"
grep -qF "Apache License" "$tree_root/LICENSE" || die "the LICENSE no longer carries the Apache License text"
grep -qF "MIT License" "$tree_root/LICENSE" || die "the LICENSE no longer carries the MIT License text"

rm -rf "$dest"
mkdir -p "$dest"
corpus_take "$tree_root" "$dest" LICENSE \
  "docs/specification/$revision" \
  "docs/docs/$revision/tutorials/security/security_best_practices.mdx" \
  "schema/$revision/schema.ts" \
  "schema/$revision/schema.json"

files="$(corpus_file_count "$dest")"
digest="$(corpus_tree_digest "$dest")"
fetched="$(corpus_fetched)"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: Model Context Protocol specification $revision

Vendored verbatim by \`scripts/vendor/mcp-spec.sh\`. Never edit a file here:
change the pin in docs/VERSIONS.md and re-run the script.

- Source: <https://github.com/$repo>, published at
  <https://modelcontextprotocol.io/specification/$revision>
- Pin: commit \`$commit\` (tag \`$tag\`, $committed)
- Fetched: $fetched
- Licence: the repository's \`LICENSE\`, vendored beside this file, states
  that the project moves from the MIT License to the Apache License 2.0:
  "All new code and specification contributions to the project are
  licensed under Apache-2.0", and contributions whose authors have not
  agreed to relicense "remain licensed under the MIT License". The file
  carries both licence texts. Both allow this unmodified copy with the
  licence beside it (Apache-2.0 section 4, MIT).
- Layout: the upstream paths, unchanged
- Files: $files
- Tree digest (sha256 over the sorted per-file \`sha256  path\` listing,
  \`PROVENANCE.md\` excluded): \`$digest\`

## What is here

- \`docs/specification/$revision/\`: the specification pages (MDX) of the
  revision: \`basic/\` (the base protocol, statelessness, versioning,
  \`transports/streamable-http.mdx\`, \`authorization/\` with client
  registration, server discovery and security considerations),
  \`server/\` (tools, resources, prompts), \`client/\`, \`changelog.mdx\`
  and \`deprecated.mdx\`.
- \`docs/docs/$revision/tutorials/security/security_best_practices.mdx\`:
  the security best practices the authorization pages cite.
- \`schema/$revision/schema.ts\` and \`schema.json\`: the normative schema.
  The schema's examples folder is not vendored.

## Refresh

1. Move the "Model Context Protocol specification source" row of
   docs/VERSIONS.md to the new revision's tag and commit.
2. Run \`scripts/vendor/mcp-spec.sh\`, read \`changelog.mdx\` and the diff
   against the citations in docs/ARCHITECTURE.md and
   docs/research/mcp-server.md, and run \`scripts/checks/versions.sh\`.
PROV

say "$files files, tree digest $digest"
