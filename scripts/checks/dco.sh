#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# The sign-off guard: every commit a pull request adds carries the author's
# Developer Certificate of Origin sign-off (the DCO file), a
# `Signed-off-by: Name <email>` trailer whose e-mail address is the author's
# (`git commit -s` writes it). Merge commits and commits by a bot account
# (an author e-mail of `<id>+<name>[bot]@users.noreply.github.com`, such as
# Dependabot's) are exempt.
#
#   dco.sh <base-ref> [head-ref]
#   dco.sh --self-test
#
# The commits are those the head added since it forked from the base.
# Exit 0 when every commit is signed off, 1 naming each that is not, 2 on a
# usage error or a base and head with no merge base.
set -euo pipefail

# check <base> <head>: prints one line per commit without its sign-off.
check() {
  local base="$1" head="$2" fork sha email trailers
  fork="$(git merge-base "$base" "$head")" || {
    echo "dco: $base and $head have no merge base" >&2
    exit 2
  }
  while read -r sha email; do
    [[ -n "$sha" ]] || continue
    [[ "$email" == *"[bot]@users.noreply.github.com" ]] && continue
    trailers="$(git log -1 --format='%(trailers:key=Signed-off-by,valueonly)' "$sha")"
    grep -qiF "<$email>" <<<"$trailers" ||
      echo "  $(git log -1 --format='%h %s' "$sha")"
  done < <(git rev-list --no-merges --format='%H %ae' "$fork..$head" | grep -v '^commit ')
}

run() {
  local found
  found="$(check "$1" "$2")"
  if [[ -n "$found" ]]; then
    echo "dco: these commits carry no Signed-off-by line with their author's e-mail address:" >&2
    echo "$found" >&2
    echo "sign each off with 'git commit -s' (see CONTRIBUTING.md, Developer Certificate of Origin)." >&2
    return 1
  fi
  echo "dco: OK, every commit is signed off by its author."
}

self_test() {
  # Global, so the EXIT trap still sees it after the function returns.
  work="$(mktemp -d)"
  trap 'chmod -R u+w "$work" && rm -r -- "$work"' EXIT
  fail() {
    echo "dco: self-test FAILED: $*" >&2
    exit 1
  }
  # A repository of its own, so no global hook, signing key or identity of
  # the caller's reaches it.
  stub_git() {
    git -C "$work" -c commit.gpgsign=false -c core.hooksPath=/dev/null "$@"
  }
  # commit <name> <email> [git commit flags]: an empty commit by that author.
  commit() {
    local name="$1" email="$2"
    shift 2
    stub_git -c user.name="$name" -c user.email="$email" \
      commit -q --allow-empty -m "change by $name" "$@"
  }
  expect() {
    local name="$1" want="$2" status=0
    (cd "$work" && run main HEAD) >"$work/out" 2>&1 || status=$?
    [[ "$status" -eq "$want" ]] || fail "$name: exit $status, want $want: $(cat "$work/out")"
  }
  stub_git init -q -b main
  commit base base@example.org
  stub_git checkout -q -b topic

  commit alice alice@example.org -s
  expect "a signed-off commit" 0
  commit 'dependabot[bot]' '49699333+dependabot[bot]@users.noreply.github.com'
  expect "a bot commit" 0
  commit bob bob@example.org
  expect "a commit without a sign-off" 1
  grep -qF 'change by bob' "$work/out" || fail "the refusal did not name bob's commit: $(cat "$work/out")"

  stub_git reset -q --hard HEAD~1
  commit carol carol@example.org -m 'Signed-off-by: mallory <mallory@example.org>'
  expect "a sign-off by someone other than the author" 1
  echo "dco: self-test OK (missing and foreign sign-offs refused; bots exempt)."
}

case "$#:${1:-}" in
  1:--self-test) self_test ;;
  1:* | 2:*) run "$1" "${2:-HEAD}" ;;
  *)
    sed -n '/^#   dco.sh/,/^$/p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
    ;;
esac
