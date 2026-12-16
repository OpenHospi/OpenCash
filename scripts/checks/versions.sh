#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Version-drift guard for the vendored specifications. docs/VERSIONS.md is
# the single source of truth; every vendored byte under docs/specs/ is hashed
# back against its row and its PROVENANCE.md. It runs offline. No
# specification governs this: our own design (.claude/rules/vendored-inputs.md).
#
#   1. every scripts/vendor/*.sh passes its --check: its PROVENANCE.md names
#      the pin its row records, and its tree (or each pinned file) hashes to
#      the digest recorded;
#   2. every directory under docs/specs/ has a PROVENANCE.md and a row of
#      docs/VERSIONS.md names it, and every PROVENANCE.md a row names exists;
#   3. every scripts/vendor/*.sh is named by a row of docs/VERSIONS.md;
#   4. no file under .vendor-cache/ is tracked, so a cache-only source never
#      reaches the tree.
#
#   scripts/checks/versions.sh              check the tree
#   scripts/checks/versions.sh --self-test  prove each check refuses a
#                                           tampered copy of the tree
#
# Exit 0 when every check passes, 1 naming each failure, 2 on a usage error.
#
# Requires: shasum, awk, git.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
matrix="docs/VERSIONS.md"

check() {
  local dir="$1" failures=0 script name corpus
  fail() {
    printf 'versions: %s\n' "$*" >&2
    failures=$((failures + 1))
  }
  cd "$dir"
  [[ -f "$matrix" ]] || {
    fail "$matrix is missing"
    return 1
  }

  for script in scripts/vendor/*.sh; do
    [[ -f "$script" ]] || continue
    name="${script##*/}"
    grep -qF "\`scripts/vendor/$name\`" "$matrix" || fail "$script is named by no row of $matrix"
    bash "$script" --check || fail "$script --check failed"
  done

  for corpus in docs/specs/*/; do
    [[ -d "$corpus" ]] || continue
    corpus="${corpus%/}"
    [[ -f "$corpus/PROVENANCE.md" ]] || fail "$corpus has no PROVENANCE.md"
    grep -qF "\`$corpus/PROVENANCE.md\`" "$matrix" || fail "$corpus is named by no row of $matrix"
  done
  while IFS= read -r corpus; do
    [[ -f "$corpus" ]] || fail "$matrix names $corpus, which is missing"
  done < <(grep -oE 'docs/specs/[A-Za-z0-9._-]+/PROVENANCE\.md' "$matrix" | sort -u)

  if git rev-parse --git-dir > /dev/null 2>&1; then
    while IFS= read -r corpus; do
      fail "$corpus is tracked; .vendor-cache/ holds cache-only material that is never committed"
    done < <(git ls-files -- .vendor-cache)
  fi

  if [[ "$failures" -gt 0 ]]; then
    printf 'versions: %s failure(s); re-run the vendor script, never edit a vendored file\n' "$failures" >&2
    return 1
  fi
  echo "versions: OK, every vendored tree matches docs/VERSIONS.md and its PROVENANCE.md."
}

self_test() {
  local work copy
  work="$(mktemp -d)"
  # shellcheck disable=SC2064 # the path is fixed now, on purpose
  trap "rm -rf '$work'" EXIT
  st_fail() {
    echo "versions: self-test FAILED: $*" >&2
    exit 1
  }
  # A fresh copy of the tree for each case, so one tampering never hides
  # another.
  fresh() {
    copy="$work/tree"
    rm -rf "$copy"
    mkdir -p "$copy/docs" "$copy/scripts" "$copy/resources/css"
    cp -R "$root/scripts/vendor" "$root/scripts/checks" "$copy/scripts/"
    cp -R "$root/docs/specs" "$copy/docs/"
    cp -R "$root/resources/css/vendor" "$copy/resources/css/"
    cp "$root/$matrix" "$copy/$matrix"
    git -C "$copy" init -q
    git -C "$copy" add -A
  }
  # Replaces every FROM in FILE with TO, leaving no backup file behind.
  swap() {
    local file="$1" from="$2" to="$3"
    awk -v from="$from" -v to="$to" '{ gsub(from, to); print }' "$file" > "$work/swap"
    mv "$work/swap" "$file"
  }
  refused() {
    local why="$1"
    if (check "$copy") > /dev/null 2> "$work/err"; then
      st_fail "$why passed"
    fi
  }

  fresh
  (check "$copy") > /dev/null 2> "$work/err" || st_fail "the untouched tree was refused: $(cat "$work/err")"

  fresh
  printf ' ' >> "$copy/docs/specs/rfc/rfc6749.txt"
  refused "a hand-edited RFC"

  fresh
  printf ' ' >> "$copy/docs/specs/owasp-asvs/5.0/en/0x15-V6-Authentication.md"
  refused "a hand-edited ASVS chapter"

  fresh
  printf 'x\n' > "$copy/docs/specs/owasp-cheatsheets/cheatsheets/Extra_Cheat_Sheet.md"
  refused "a file added to a vendored tree"

  fresh
  rm "$copy/docs/specs/owasp-cheatsheets/cheatsheets/Multi_Tenant_Security_Cheat_Sheet.md"
  refused "a file removed from a vendored tree"

  fresh
  printf 'x\n' > "$copy/docs/specs/openid-connect-core/notes.txt"
  refused "an unpinned file beside a pinned document"

  fresh
  printf '\n' >> "$copy/docs/specs/nist-pqc/NIST.FIPS.203.pdf"
  refused "a hand-edited NIST standard"

  fresh
  commit="$(grep -F '| OWASP ASVS source |' "$copy/$matrix" | grep -oE '[0-9a-f]{40}' | head -n1)"
  [[ -n "$commit" ]] || st_fail "the matrix names no OWASP ASVS commit"
  swap "$copy/$matrix" "$commit" "$(printf '0%.0s' {1..40})"
  refused "a pin moved without re-vendoring"

  fresh
  digest="$(grep -A1 -F -- '- Tree digest' "$copy/docs/specs/owasp-cheatsheets/PROVENANCE.md" | grep -oE '[0-9a-f]{64}' | head -n1)"
  [[ -n "$digest" ]] || st_fail "the OWASP Cheat Sheet Series PROVENANCE.md records no tree digest"
  swap "$copy/docs/specs/owasp-cheatsheets/PROVENANCE.md" "$digest" "$(printf '0%.0s' {1..64})"
  refused "a stale PROVENANCE.md digest"

  fresh
  printf '%%PDF-x\n' > "$copy/docs/specs/ncsc-tls/TLS_guidelines_2026-12_NL_v1.0.pdf"
  refused "a copy of a cache-only source in the tree"
  grep -qF "is cache only" "$work/err" || st_fail "the refusal did not name the cache-only source"

  fresh
  rm "$copy/docs/specs/rfc/PROVENANCE.md"
  refused "a missing PROVENANCE.md"

  fresh
  mkdir -p "$copy/docs/specs/unlisted"
  printf 'x\n' > "$copy/docs/specs/unlisted/PROVENANCE.md"
  refused "a vendored tree no row names"

  fresh
  mkdir -p "$copy/.vendor-cache/ncsc-tls"
  printf 'x\n' > "$copy/.vendor-cache/ncsc-tls/page.pdf"
  git -C "$copy" add -f .vendor-cache/ncsc-tls/page.pdf
  refused "a tracked cache-only file"
  grep -qF '.vendor-cache/ncsc-tls/page.pdf is tracked' "$work/err" || st_fail "the refusal did not name the cached file"

  echo "versions: self-test OK (an untouched tree passed; an edited RFC, ASVS chapter or NIST standard, an added or removed vendored file, an unpinned file, a moved pin, a stale digest, a cache-only copy in the tree, a missing PROVENANCE.md, an unlisted tree and a tracked cache file were each refused)."
}

case "${1:-}" in
  "") check "$root" ;;
  --self-test) self_test ;;
  *)
    echo "usage: scripts/checks/versions.sh [--self-test]" >&2
    exit 2
    ;;
esac
