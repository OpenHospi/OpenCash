#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# shellcheck disable=SC2154 # the corpus_* variables are set by scripts/vendor/lib/corpus.sh
# scripts/vendor/laravel-rust-docs.sh
#
# Vendors the Laravel for Rust documentation into
# docs/specs/laravel-rust-docs/: the Markdown docs bundled in the
# `laravel-rust` crate at exactly the version Cargo.lock resolves, downloaded
# from crates.io and verified against the checksum Cargo.lock records (the
# "Laravel for Rust crate documentation" row of docs/VERSIONS.md repeats
# both). The crate's docs/ tree, LICENSE.md, README.md and UPGRADE.md are
# kept at the crate's own layout under crate/. MIT.
#
# The site https://laravel.com/rust/docs renders the same Markdown (with
# site links) from the framework's moving 0.x branch; it is not a separate
# source, so it is not fetched.
#
# Usage:
#   scripts/vendor/laravel-rust-docs.sh          fetch and stamp
#   scripts/vendor/laravel-rust-docs.sh --check  fetch nothing; check the tree,
#                                                the pin and Cargo.lock agree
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

dest="docs/specs/laravel-rust-docs"
crate="laravel-rust"
pin="$(corpus_pin_cell "Laravel for Rust crate documentation")"
version="$(corpus_pin_field version "$pin")"
checksum="$(corpus_pin_field checksum "$pin")"
want_digest="$(corpus_pin_sha256 "$pin")"
grep -qE '^[0-9]+\.[0-9]+\.[0-9]+$' <<< "$version" || die "the pin names no plain version: '$version'"
grep -qE '^[0-9a-f]{64}$' <<< "$checksum" || die "the pin names no crate checksum"

# The version and checksum Cargo.lock records for the registry crate.
locked() {
  awk -v name="$crate" '
    /^\[\[package\]\]/ { n = ""; v = ""; c = ""; s = "" }
    /^name = / { n = $3; gsub(/"/, "", n) }
    /^version = / { v = $3; gsub(/"/, "", v) }
    /^source = "registry/ { s = 1 }
    /^checksum = / { c = $3; gsub(/"/, "", c); if (n == name && s) { print v, c; exit } }
  ' Cargo.lock
}

check_lock() {
  local lv lc
  read -r lv lc <<< "$(locked)"
  [[ "$lv" = "$version" ]] || corpus_fail "Cargo.lock resolves $crate $lv, $corpus_matrix pins $version"
  [[ "$lc" = "$checksum" ]] || corpus_fail "Cargo.lock records checksum $lc for $crate, $corpus_matrix pins $checksum"
}

case "${1:-}" in
  --check)
    corpus_require shasum awk
    corpus_check_provenance "$dest"
    # scripts/checks/versions.sh --self-test checks a copy of the tree
    # without Cargo.lock; everywhere else Cargo.lock is present and compared.
    if [[ -f Cargo.lock ]]; then
      check_lock
    else
      say "note: no Cargo.lock here; checked the pin and the tree only"
    fi
    corpus_check_pin "$dest/PROVENANCE.md" Version "$version"
    corpus_check_pin "$dest/PROVENANCE.md" "Crate checksum" "$checksum"
    corpus_check_tree "$dest/crate" "$dest/PROVENANCE.md" "Crate tree digest"
    got="$(corpus_tree_digest "$dest/crate")"
    [[ "$got" = "$want_digest" ]] || corpus_fail "$dest/crate hashes to $got, $corpus_matrix pins $want_digest"
    stray="$(find "$dest" -mindepth 1 -maxdepth 1 ! -name crate ! -name PROVENANCE.md | head -n1)"
    [[ -z "$stray" ]] || corpus_fail "$stray is not part of the vendored crate documentation"
    corpus_check_done "$dest $crate $version"
    exit 0
    ;;
  "") ;;
  *) die "usage: scripts/vendor/laravel-rust-docs.sh [--check]" ;;
esac

corpus_require curl tar shasum jq
check_lock
[[ "$corpus_failures" -eq 0 ]] || die "Cargo.lock and $corpus_matrix disagree; fix the drift first"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

say "$crate $version from crates.io"
meta="$(corpus_get "https://crates.io/api/v1/crates/$crate/$version")" || die "cannot read $crate $version on crates.io"
registry_sum="$(jq -r '.version.checksum // empty' <<< "$meta")"
licence="$(jq -r '.version.license // empty' <<< "$meta")"
published="$(jq -r '.version.created_at // empty' <<< "$meta")"
[[ "$registry_sum" = "$checksum" ]] || die "crates.io records checksum $registry_sum for $crate $version, the pin $checksum"
[[ "$licence" = "MIT" ]] || die "crates.io records licence '$licence'; read it and record the new terms"
newest="$(corpus_get "https://crates.io/api/v1/crates/$crate" | jq -r '.crate.max_stable_version // .crate.max_version // empty')"
[[ "$newest" = "$version" ]] || say "note: crates.io's newest $crate is ${newest:-unstated}, the pin $version"

corpus_download "https://static.crates.io/crates/$crate/$crate-$version.crate" "$tmp/crate.tgz" ||
  die "download of $crate $version failed"
got="$(corpus_sha256 "$tmp/crate.tgz")"
[[ "$got" = "$checksum" ]] || die "$crate-$version.crate hashes to $got, the pin $checksum"
mkdir -p "$tmp/x"
tar -xzf "$tmp/crate.tgz" -C "$tmp/x"
src="$tmp/x/$crate-$version"
[[ -d "$src/docs" ]] || die "$crate $version bundles no docs/"
vcs="$(jq -r '.git.sha1 // empty' "$src/.cargo_vcs_info.json")"
grep -q '^The MIT License (MIT)' "$src/LICENSE.md" || die "LICENSE.md is no longer the MIT licence; read it"

rm -rf "$dest"
mkdir -p "$dest/crate"
corpus_take "$src" "$dest/crate" docs LICENSE.md README.md UPGRADE.md
digest="$(corpus_tree_digest "$dest/crate")"
[[ "$digest" = "$want_digest" ]] || die "the vendored files hash to $digest, $corpus_matrix pins $want_digest"
files="$(corpus_file_count "$dest/crate")"
pages="$(find "$dest/crate/docs" -type f -name '*.md' | wc -l | tr -d '[:space:]')"
fetched="$(corpus_fetched)"

cat > "$dest/PROVENANCE.md" << PROV
<!-- This file describes vendored third-party material; the bytes beside it
     keep their upstream licence, not the licence of this repository. -->

# Provenance: Laravel for Rust $version documentation (crate \`$crate\`)

Vendored verbatim by \`scripts/vendor/laravel-rust-docs.sh\`. Never edit a
file here: change the pin in docs/VERSIONS.md (with Cargo.lock) and re-run
the script.

- Source: <https://crates.io/crates/$crate/$version>, the crate file
  <https://static.crates.io/crates/$crate/$crate-$version.crate>
- Version: $version (published $published), the version Cargo.lock resolves
- Crate checksum: \`$checksum\` (sha256 of the \`.crate\` file; Cargo.lock's
  \`checksum\` and crates.io's record, both verified)
- Upstream commit: \`$vcs\` of <https://github.com/laravel/rust-framework>
  (the crate's \`.cargo_vcs_info.json\`; tag \`v$version\`)
- Fetched: $fetched
- Mode: vendored
- Files: $files under \`crate/\` ($pages Markdown pages in \`crate/docs/\`,
  the two images they embed, and \`LICENSE.md\`, \`README.md\`,
  \`UPGRADE.md\`), at the crate's own layout
- Crate tree digest (sha256 over the sorted per-file \`sha256  path\`
  listing of \`crate/\`): \`$digest\`
- Licence: MIT, the crate's \`license\` and its \`LICENSE.md\`, quoted as
  read: "The MIT License (MIT) / Copyright (c) Laravel Holdings Inc. /
  Permission is hereby granted, free of charge, to any person obtaining a
  copy of this software and associated documentation files (the
  "Software"), to deal in the Software without restriction, including
  without limitation the rights to use, copy, modify, merge, publish,
  distribute, sublicense, and/or sell copies of the Software, [...] The
  above copyright notice and this permission notice shall be included in
  all copies or substantial portions of the Software." The full notice is
  \`crate/LICENSE.md\`.

<https://laravel.com/rust/docs> serves the same Markdown with site-relative
links, from the framework's moving \`0.x\` branch (each page also at
\`<page>.md\`); the site states only "© 2026 Laravel" and no licence. It is
not vendored: these crate docs are the ones that match the locked version.
\`.agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs\` finds the
same docs in the locally installed crate.

## Refresh

1. After \`cargo update -p $crate\` (see the \`upgrading-laravel-rust\`
   skill), read the new version and checksum from Cargo.lock.
2. Move the "Laravel for Rust crate documentation" row of docs/VERSIONS.md
   to them and to the digest the script reports, and the "laravel-rust
   crate" row of the toolchain table.
3. Run \`scripts/vendor/laravel-rust-docs.sh\`, read \`crate/UPGRADE.md\`
   and the changed pages, and run \`scripts/checks/versions.sh\`.
PROV
say "$files files ($pages pages), digest $digest"
