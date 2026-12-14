#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# The pending-work guard (no specification governs it: our own design). A
# TODO marker in first-party code names the issue that tracks it, as
# `TODO(#123)`, so no pending work hides in the tree; FIXME, HACK, XXX and WIP
# are not markers this project uses and are refused outright. With a
# token (GH_TOKEN, or a signed-in gh) the guard also asks GitHub that every
# named issue is open; without one it checks the form alone.
#
# Usage:
#   scripts/checks/todo-issues.sh              check the tree
#   scripts/checks/todo-issues.sh --offline    the form alone, no GitHub call
#   scripts/checks/todo-issues.sh --self-test
#
# Exit 0 when clean, 1 naming each marker that fails, 2 on a usage error.
set -euo pipefail

readonly DIRS=(src tests database resources scripts .github build.rs vite.config.ts)
readonly MARKER='\b(TODO|FIXME|XXX|HACK|WIP)\b'
readonly LINKED='\bTODO\(#[0-9]+\)'

# markers <tree>: `file:line:text` of every marker, skipping this script.
markers() {
  local tree="$1" dir present=()
  for dir in "${DIRS[@]}"; do
    if [[ -e "$tree/$dir" ]]; then present+=("$dir"); fi
  done
  [[ "${#present[@]}" -gt 0 ]] || return 0
  (cd "$tree" && grep -rnEI "$MARKER" -- "${present[@]}" 2>/dev/null || true) |
    grep -v '^scripts/checks/todo-issues\.sh:' || true
}

check() {
  local tree="$1" online="$2" found unlinked numbers n state failed=0
  found="$(markers "$tree")"
  unlinked="$(grep -vE "$LINKED" <<<"$found" | grep -v '^$' || true)"
  if [[ -n "$unlinked" ]]; then
    echo "todo-issues: write pending work as TODO(#<issue>); FIXME, HACK, XXX and WIP are not used:" >&2
    cut -d: -f1,2 <<<"$unlinked" | sed 's/^/  /' >&2
    failed=1
  fi
  if [[ "$online" -eq 1 ]]; then
    numbers="$(grep -oE "$LINKED" <<<"$found" | grep -oE '[0-9]+' | sort -un || true)"
    for n in $numbers; do
      state="$(gh issue view "$n" --json state --jq .state 2>/dev/null || echo MISSING)"
      if [[ "$state" != OPEN ]]; then
        echo "todo-issues: #$n is $state, but a marker still points at it" >&2
        failed=1
      fi
    done
  fi
  [[ "$failed" -eq 0 ]] || return 1
  echo "todo-issues: OK, every pending-work marker names an issue."
}

self_test() {
  local work tree
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  tree="$work/repo"
  mkdir -p "$tree/src"
  fail() {
    echo "todo-issues: self-test FAILED: $*" >&2
    exit 1
  }
  printf '// TODO(#12): split the ledger\nfn main() {}\n' >"$tree/src/main.rs"
  check "$tree" 0 >/dev/null 2>&1 || fail "a linked marker was refused"
  printf '// TODO: later\n' >"$tree/src/later.rs"
  if check "$tree" 0 >/dev/null 2>"$work/err"; then fail "an unlinked marker passed"; fi
  grep -qF 'src/later.rs:1' "$work/err" || fail "the refusal did not name the file and line"
  rm "$tree/src/later.rs"
  printf '// FIXME(#3): a linked FIXME is still refused\n' >"$tree/src/fixme.rs"
  if check "$tree" 0 >/dev/null 2>&1; then fail "a FIXME passed"; fi
  rm "$tree/src/fixme.rs"
  printf '// a todo list, lower case, is prose\n' >"$tree/src/prose.rs"
  check "$tree" 0 >/dev/null 2>&1 || fail "lower-case prose was refused"
  echo "todo-issues: self-test OK."
}

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
case "$#:${1:-}" in
  0:)
    if command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1; then
      check "$root" 1
    else
      check "$root" 0
    fi
    ;;
  1:--offline) check "$root" 0 ;;
  1:--self-test) self_test ;;
  *)
    sed -n '/^# Usage:/,/^$/p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
    ;;
esac
