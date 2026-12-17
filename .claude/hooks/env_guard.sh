#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
#
# Claude Code PreToolUse hook (matcher: Bash, and Read|Edit|Write).
# Keeps environment files (`.env`, `.env.*` except `.env.example`) out of
# the session and out of git:
#   - Read, Edit or Write of one
#   - a shell command that names one (cat, source, cp, grep, an editor);
#     only the words of the commands that run count (simple_commands in
#     lib.sh), so a heredoc or a quoted argument that mentions one passes
#   - `git add` naming one, and a `git commit` while one is staged
# The permission deny rules in .claude/settings.json cover the Read tool too;
# this hook also covers the shell and git paths those rules cannot see.
#
# Exit 2 blocks; exit 0 allows. Without jq it allows (the deny rules remain).

set -euo pipefail
# shellcheck source-path=SCRIPTDIR source=lib.sh
source "$(dirname "$0")/lib.sh"

if [[ "${1:-}" == --self-test ]]; then
  self="${BASH_SOURCE[0]}"
  expect() {
    local want="$1" tool="$2" key="$3" value="$4" got=0
    jq -n --arg t "$tool" --arg k "$key" --arg v "$value" '{tool_name: $t, tool_input: {($k): $v}}' |
      bash "$self" >/dev/null 2>&1 || got=$?
    if [[ "$got" != "$want" ]]; then
      echo "env_guard: self-test FAILED: $tool '$value' gave exit $got, expected $want" >&2
      exit 1
    fi
  }
  e=".env"
  expect 2 Read file_path "/repo/$e"
  expect 2 Read file_path "/repo/$e.local"
  expect 0 Read file_path "/repo/$e.example"
  expect 2 Bash command "cat $e"
  expect 2 Bash command "git add $e.production"
  expect 2 Bash command "git add $e,"
  expect 0 Bash command "git add $e.example"
  expect 0 Bash command "git commit -m 'list the settings in $e.example.'"
  expect 0 Bash command "git add $e.example && gh pr create --body 'adds them to $e.example, with paths'"
  expect 2 Bash command "cp $e /tmp/x"
  expect 2 Bash command "echo x > $e"
  expect 2 Bash command "printf x 2>&1 >>$e"
  expect 2 Bash command "git log >$e"
  expect 2 Bash command "> $e"
  expect 2 Bash command "cat \"my dir/$e\""
  expect 2 Bash command "gh issue list; cat $e"
  expect 2 Bash command "echo \"\$(cat $e)\""
  expect 2 Bash command "python3 -c \"print(open('$e').read())\""
  expect 2 Bash command $'bash <<EOF\nsource '"$e"$'\nEOF'
  expect 2 Bash command "git log -p; git add $e"
  expect 0 Bash command $'cat > notes.md <<\'EOF\'\nnever cat '"$e"$' or source '"$e"$'\nEOF'
  expect 0 Bash command "git commit -m 'never cat $e or cp $e'"
  expect 0 Bash command "git log -- $e"
  echo "env_guard: self-test passed"
  exit 0
fi

payload="$(cat)" || exit 0
command -v jq >/dev/null 2>&1 || exit 0

tool="$(printf '%s' "$payload" | jq -r '.tool_name // empty' 2>/dev/null || true)"

is_env_file() {
  local base
  base="$(basename -- "$1")"
  base="${base//[\"\']/}"
  # A file named at the end of a sentence or in a list carries the punctuation.
  base="${base%%[.,:!?]}"
  [[ "$base" == ".env" || ("$base" == .env.* && "$base" != ".env.example") ]]
}

case "$tool" in
Read | Edit | Write)
  file="$(printf '%s' "$payload" | jq -r '.tool_input.file_path // empty' 2>/dev/null || true)"
  if [[ -n "$file" ]] && is_env_file "$file"; then
    echo "BLOCKED: $file holds secrets and is never read or written from a session. Use .env.example for variable names; ask the owner for a value." >&2
    exit 2
  fi
  exit 0
  ;;
Bash) ;;
*) exit 0 ;;
esac

cmd="$(printf '%s' "$payload" | jq -r '.tool_input.command // empty' 2>/dev/null || true)"
[[ -n "$cmd" ]] || exit 0

# Prints the first word of the simple command $1 that names an environment
# file, by its last path component, so a message that only mentions one
# passes.
named_env_file() {
  local -a w=()
  local x
  IFS=$'\x1f' read -r -a w <<<"$1"
  for x in ${w[@]+"${w[@]}"}; do
    if is_env_file "$x"; then
      printf '%s' "$x"
      return 0
    fi
  done
}

commits=0
while IFS= read -r segment; do
  sub="$(git_subcommand "$segment")"
  [[ "$sub" == commit ]] && commits=1
  named="$(named_env_file "$segment")"
  [[ -n "$named" ]] || continue
  if [[ "$sub" == add ]]; then
    echo "BLOCKED: $named must never be committed (.gitignore keeps .env and .env.*; only .env.example is tracked)." >&2
    exit 2
  fi
  first="${segment%%$'\x1f'*}"
  if ! [[ "${first##*/}" == gh || ("${first##*/}" == git && "$sub" =~ ^(status|check-ignore|ls-files|log|commit)$) ]]; then
    echo "BLOCKED: this command reads or moves an environment file ($named). Secrets stay out of the session; use .env.example for names and ask the owner for values." >&2
    exit 2
  fi
done < <(simple_commands "$cmd")

if ((commits)); then
  dir="$(printf '%s' "$payload" | jq -r '.cwd // empty' 2>/dev/null || true)"
  dir="${dir:-${CLAUDE_PROJECT_DIR:-.}}"
  if git -C "$dir" rev-parse --show-toplevel >/dev/null 2>&1; then
    while IFS= read -r path; do
      if [[ -n "$path" ]] && is_env_file "$path"; then
        echo "BLOCKED: $path is staged. Unstage it with 'git restore --staged <path>'; environment files are never committed." >&2
        exit 2
      fi
    done < <(git -C "$dir" diff --cached --name-only --diff-filter=ACMR)
  fi
fi

exit 0
