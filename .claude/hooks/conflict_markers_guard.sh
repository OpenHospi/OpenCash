#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
#
# Claude Code PreToolUse hook (matcher: Bash).
# Blocks a `git commit` (one that runs, not one a heredoc or a quoted
# argument mentions) BEFORE it runs while a file it would commit, in the
# checkout the command runs in, holds a merge-conflict marker: a staged blob
# (`git show :<path>`), and the working-tree copy of each file the same
# command stages first (`git add <paths>`, `git commit -a`), which is not
# staged yet when the hook runs.
#
#   conflict_markers_guard.sh < payload.json
#   conflict_markers_guard.sh --self-test
#
# Exit 2 blocks; exit 0 allows.

set -euo pipefail
# shellcheck source-path=SCRIPTDIR source=lib.sh
source "$(dirname "$0")/lib.sh"

if [[ "${1:-}" == --self-test ]]; then
  self="${BASH_SOURCE[0]}"
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' EXIT
  git init -q "$work"
  printf 'clean\n' >"$work/tracked.md"
  git -C "$work" add tracked.md
  # Built here, so this file holds no marker line of its own.
  marker="$(printf '%.0s<' 1 2 3 4 5 6 7) HEAD"
  expect() {
    local want="$1" command="$2" got=0
    jq -n --arg c "$command" --arg d "$work" '{tool_name: "Bash", tool_input: {command: $c}, cwd: $d}' |
      bash "$self" >/dev/null 2>&1 || got=$?
    if [[ "$got" != "$want" ]]; then
      echo "conflict_markers_guard: self-test FAILED: '$command' gave exit $got, expected $want" >&2
      exit 1
    fi
  }
  printf 'a\n%s\nb\n' "$marker" >"$work/f.md"
  expect 2 "git add f.md && git commit -m x"
  expect 2 "git add -- f.md; git commit -m x"
  expect 2 "git add -A && git commit -m x"
  expect 2 "git add . && git commit -sm 'a message'"
  expect 0 "git add tracked.md && git commit -m x"
  expect 0 "git add f.md"
  expect 0 "git commit -m 'never git add f.md && git commit'"
  printf 'clean\n%s\n' "$marker" >"$work/tracked.md"
  expect 2 "git commit -am x"
  expect 2 "git commit --all -m x"
  expect 0 "git commit -m x"
  git -C "$work" add tracked.md
  expect 2 "git commit -m x"
  printf 'clean\n' >"$work/tracked.md"
  git -C "$work" add tracked.md
  expect 0 "git add tracked.md && git commit -m x"
  echo "conflict_markers_guard: self-test passed"
  exit 0
fi

# Prints, NUL-separated, the words after the git subcommand of the simple
# command $1 (words joined by \x1f, as simple_commands prints them).
git_args() {
  local -a w=()
  local j sub
  IFS=$'\x1f' read -r -a w <<<"$1"
  sub="$(git_subcommand "$1")"
  for ((j = 0; j < ${#w[@]}; j++)); do
    [[ "${w[j]##*/}" == git ]] && break
  done
  for ((j = j + 1; j < ${#w[@]}; j++)); do
    [[ "${w[j]}" == "$sub" ]] && break
  done
  for ((j = j + 1; j < ${#w[@]}; j++)); do
    printf '%s\0' "${w[j]}"
  done
}

read_payload || exit 0
cmd="$(field '.tool_input.command')"
[[ -n "$cmd" ]] || exit 0
commits=0 all=0
added=()
while IFS= read -r segment; do
  case "$(git_subcommand "$segment")" in
  commit)
    commits=1
    while IFS= read -r -d '' arg; do
      [[ "$arg" == --all || "$arg" =~ ^-[A-Za-z]*a[A-Za-z]*$ ]] && all=1
    done < <(git_args "$segment")
    ;;
  add)
    paths=() options=1 every=0
    while IFS= read -r -d '' arg; do
      if ((options)) && [[ "$arg" == -- ]]; then
        options=0
      elif ((options)) && [[ "$arg" == -* ]]; then
        [[ "$arg" =~ ^(-A|--all|-u|--update)$ ]] && every=1
      else
        paths+=("$arg")
      fi
    done < <(git_args "$segment")
    if ((every && ${#paths[@]} == 0)); then paths=(":/"); fi
    added+=(${paths[@]+"${paths[@]}"})
    ;;
  esac
done < <(simple_commands "$cmd")
((commits)) || exit 0

# The checkout the command runs in: a leading `cd <dir>`, a `git -C <dir>`,
# else the session's working directory.
dir="$(sed -nE 's/^[[:space:]]*cd[[:space:]]+([^&;[:space:]]+).*/\1/p' <<<"$cmd" | head -n 1)"
[[ -n "$dir" ]] || dir="$(sed -nE 's/.*git[[:space:]]+-C[[:space:]]+([^[:space:]]+)[[:space:]].*commit.*/\1/p' <<<"$cmd" | head -n 1)"
cwd="$(field '.cwd')"
dir="${dir:-${cwd:-${CLAUDE_PROJECT_DIR:-.}}}"
dir="${dir//[\"\']/}"
[[ "$dir" == /* || -z "$cwd" ]] || dir="$cwd/$dir"
git -C "$dir" rev-parse --show-toplevel >/dev/null 2>&1 || exit 0

found=0
holds_marker() {
  grep -IqE '^(<{7}( |$)|={7}$|>{7}( |$)|\|{7}( |$))'
}
while IFS= read -r -d '' path; do
  if git -C "$dir" show ":$path" 2>/dev/null | holds_marker; then
    echo "conflict marker in staged file: $path" >&2
    found=1
  fi
done < <(git -C "$dir" diff --cached --name-only --diff-filter=ACMR -z)

# The files the command stages before it commits, read from the working tree.
to_stage() {
  if ((${#added[@]})); then
    git -C "$dir" ls-files -z -m -o --exclude-standard -- "${added[@]}" 2>/dev/null || true
  fi
  if ((all)); then
    git -C "$dir" ls-files -z -m 2>/dev/null || true
  fi
}
while IFS= read -r -d '' path; do
  if [[ -f "$dir/$path" ]] && holds_marker <"$dir/$path"; then
    echo "conflict marker in file to commit: $path" >&2
    found=1
  fi
done < <(to_stage)

if [[ "$found" -eq 1 ]]; then
  echo "BLOCKED: a file to commit holds an unresolved merge conflict; resolve it before you commit." >&2
  exit 2
fi
exit 0
