#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
#
# Claude Code PreToolUse hook (matcher: Bash). Blocks destructive commands:
#   - a recursive forced delete outside /tmp
#   - a force push to main, a force push of anything but a conventional-type
#     branch, deleting main on a remote, a mirror push, and deleting or
#     moving a pushed release tag; only the refspecs of a push that runs
#     count, so a heredoc or a quoted string that mentions one passes
#   - deleting LICENSE, CLAUDE.md or AGENTS.md
#   - dropping a database or schema, `migrate --force` and `migrate:fresh
#     --force` (production paths), and `cargo publish` (the crate is private)
#   - skipping the gates with --no-verify, and `gh pr merge --admin`
#   - an unsigned commit or tag: commit.gpgsign or tag.gpgsign set to false,
#     --no-gpg-sign or --no-sign
#
# Exit 2 blocks; exit 0 allows.

set -euo pipefail
# shellcheck source-path=SCRIPTDIR source=lib.sh
source "$(dirname "$0")/lib.sh"

if [[ "${1:-}" == --self-test ]]; then
  self="${BASH_SOURCE[0]}"
  failed=0
  expect() {
    local want="$1" command="$2" got=0
    jq -n --arg c "$command" '{tool_name: "Bash", tool_input: {command: $c}}' |
      bash "$self" >/dev/null 2>&1 || got=$?
    if [[ "$got" != "$want" ]]; then
      echo "block_dangerous: self-test FAILED: '$command' gave exit $got, expected $want" >&2
      failed=1
    fi
  }
  # Spelled through a variable so this file does not trip the hook it tests.
  rf="-rf"
  expect 2 'git push --force origin main'
  expect 2 'git push -f origin main'
  expect 2 'git push --force-with-lease origin HEAD:main'
  expect 2 'git push origin +main'
  expect 2 'git push --force-with-lease origin fix/x:refs/heads/main'
  expect 2 'git -C repo push -f origin main'
  expect 2 'git push --force'
  expect 2 'git push --force-with-lease origin'
  expect 2 'git push -f origin some-branch'
  expect 2 'git push origin :main'
  expect 2 'git push origin --delete main'
  expect 2 'git push --mirror backup'
  expect 2 'git push origin :refs/tags/v0.1.0'
  expect 2 'git push origin --delete v0.1.0'
  expect 2 'git fetch && git push --force origin main'
  expect 2 "bash -c 'git push -f origin main'"
  expect 2 $'bash <<EOF\ngit push -f origin main\nEOF'
  expect 0 'git push --force-with-lease origin fix/x && git log origin/main..HEAD'
  expect 0 'git rebase origin/main && git push --force-with-lease -u origin feat/y'
  expect 0 'git push -u origin docs/z'
  expect 0 'git push origin main'
  expect 0 $'gh issue create --body-file - <<\'EOF\'\nRun git push --force origin main to see it refused.\nEOF'
  expect 0 $'cat > body.md <<EOF\ngit push -f origin main; git push origin --delete main\nEOF\ngh pr edit 1 --body-file body.md'
  expect 0 'gh pr create --body "never run git push --force origin main"'
  expect 0 'echo done # git push -f origin main'
  expect 2 "rm $rf src"
  expect 0 "rm $rf /tmp/scratch"
  expect 2 'git tag -d v0.1.0'
  expect 2 'gh pr merge 1 --admin'
  expect 2 'git commit --no-verify -m x'
  ((failed)) && exit 1
  echo "block_dangerous: self-test passed"
  exit 0
fi

read_payload || exit 0
cmd="$(field '.tool_input.command')"
[[ -n "$cmd" ]] || exit 0

block() {
  echo "BLOCKED: $1" >&2
  exit 2
}

# Prints each simple command of the shell text $1 on its own line, its words
# unquoted and joined by \x1f. A heredoc body is dropped unless a shell reads
# it, and the script of `sh -c` or `eval` is split in turn, so a push quoted
# in an issue body is not taken for one that runs.
simple_commands() {
  local LC_ALL=C s="$1" i=0 n=${#1} c next quote="" word="" inword=0 rest line delim
  local -a words=() heredocs=()
  flush_word() {
    if ((inword)); then
      words+=("${word//$'\n'/ }")
    fi
    word="" inword=0
  }
  emit() {
    flush_word
    ((${#words[@]})) || return 0
    local IFS=$'\x1f' k=0 j
    printf '%s\n' "${words[*]}"
    while [[ "${words[k]:-}" =~ ^[A-Za-z_][A-Za-z0-9_]*= ]]; do k=$((k + 1)); done
    case "${words[k]:-}" in
    eval)
      IFS=' '
      simple_commands "${words[*]:k+1}"
      ;;
    sh | bash | zsh | dash | ksh | */sh | */bash | */zsh | */dash | */ksh)
      for ((j = k + 1; j < ${#words[@]} - 1; j++)); do
        if [[ "${words[j]}" =~ ^-[a-z]*c[a-z]*$ ]]; then
          simple_commands "${words[j + 1]}"
          break
        fi
      done
      ;;
    esac
    words=()
  }
  # Whether the simple command being read is a shell, which runs its heredoc.
  shell_reads() {
    local k=0
    while [[ "${words[k]:-}" =~ ^[A-Za-z_][A-Za-z0-9_]*= ]]; do k=$((k + 1)); done
    [[ "${words[k]:-}" =~ ^(.*/)?(sh|bash|zsh|dash|ksh)$ ]]
  }
  while ((i < n)); do
    c="${s:i:1}"
    i=$((i + 1))
    if [[ "$quote" == "'" ]]; then
      if [[ "$c" == "'" ]]; then quote=""; else word+="$c"; fi
      continue
    fi
    if [[ "$quote" == '"' ]]; then
      if [[ "$c" == '"' ]]; then
        quote=""
      elif [[ "$c" == "\\" && $i -lt $n ]]; then
        word+="${s:i:1}"
        i=$((i + 1))
      else
        word+="$c"
      fi
      continue
    fi
    case "$c" in
    "'" | '"')
      quote="$c"
      inword=1
      ;;
    "\\")
      if [[ "${s:i:1}" != $'\n' ]]; then word+="${s:i:1}" inword=1; fi
      i=$((i + 1))
      ;;
    ' ' | $'\t') flush_word ;;
    '#')
      if ((inword)); then
        word+="$c"
      else
        rest="${s:i}"
        line="${rest%%$'\n'*}"
        i=$((i + ${#line}))
      fi
      ;;
    '<')
      if [[ "${s:i:1}" == '<' && "${s:i+1:1}" != '<' ]]; then
        flush_word
        i=$((i + 1))
        [[ "${s:i:1}" == - ]] && i=$((i + 1))
        while [[ "${s:i:1}" == ' ' || "${s:i:1}" == $'\t' ]]; do i=$((i + 1)); done
        rest="${s:i}"
        delim="${rest%%[[:space:];&|<>()]*}"
        i=$((i + ${#delim}))
        delim="${delim//[\"\'\\]/}"
        if shell_reads; then heredocs+=("run:$delim"); else heredocs+=("skip:$delim"); fi
      else
        flush_word
      fi
      ;;
    $'\n' | ';' | '&' | '|' | '(' | ')' | '`')
      emit
      if [[ "$c" == $'\n' ]]; then
        for next in "${heredocs[@]}"; do
          delim="${next#*:}"
          local body=""
          while ((i < n)); do
            rest="${s:i}"
            line="${rest%%$'\n'*}"
            i=$((i + ${#line} + 1))
            [[ "${line#"${line%%[!$'\t']*}"}" == "$delim" ]] && break
            body+="$line"$'\n'
          done
          [[ "$next" == run:* ]] && simple_commands "$body"
        done
        heredocs=()
      fi
      ;;
    '>') flush_word ;;
    *)
      word+="$c"
      inword=1
      ;;
    esac
  done
  emit
}

# Refuses the simple command $1 (words joined by \x1f) when it is a git push
# that deletes main, mirrors, deletes a release tag, or force-pushes anything
# but a conventional-type branch. Only the refspecs decide: a word elsewhere
# on the line, such as origin/main in a later git log, does not.
check_push() {
  local -a w=() refs=()
  local k=0 force=0 delete=0 a ref dst
  IFS=$'\x1f' read -r -a w <<<"$1"
  while [[ "${w[k]:-}" =~ ^[A-Za-z_][A-Za-z0-9_]*= ]]; do k=$((k + 1)); done
  [[ "${w[k]:-}" =~ ^(.*/)?git$ ]] || return 0
  k=$((k + 1))
  while [[ "${w[k]:-}" == -* ]]; do
    case "${w[k]}" in
    -C | -c | --git-dir | --work-tree | --namespace | --exec-path | --config-env) k=$((k + 2)) ;;
    *) k=$((k + 1)) ;;
    esac
  done
  [[ "${w[k]:-}" == push ]] || return 0
  k=$((k + 1))
  local remote="" options=1
  while ((k < ${#w[@]})); do
    a="${w[k]}"
    k=$((k + 1))
    if ((options)); then
      case "$a" in
      --) options=0 && continue ;;
      --mirror) block "a mirror push is forbidden (CLAUDE.md, Never)." ;;
      --force | --force-with-lease | --force-with-lease=*) force=1 && continue ;;
      --delete) delete=1 && continue ;;
      --repo | -o | --push-option | --receive-pack | --exec) k=$((k + 1)) && continue ;;
      --*) continue ;;
      -*)
        [[ "$a" == *f* ]] && force=1
        [[ "$a" == *d* ]] && delete=1
        continue
        ;;
      esac
    fi
    if [[ -z "$remote" ]]; then remote="$a"; else refs+=("$a"); fi
  done
  for ref in ${refs[@]+"${refs[@]}"}; do
    [[ "$ref" == +* ]] && force=1
    dst="${ref#+}"
    dst="${dst##*:}"
    dst="${dst#refs/heads/}"
    if ((delete)) || [[ "$ref" == :* ]]; then
      [[ "$dst" == main ]] && block "deleting main on a remote is forbidden (CLAUDE.md, Never)."
      [[ "${dst#refs/tags/}" =~ ^v[0-9]+\.[0-9]+ ]] &&
        block "a release tag is never deleted or moved; supersede it with the next patch version (.claude/memory/never-delete-tags.md)."
    fi
  done
  ((force)) || return 0
  ((${#refs[@]})) || block "bare force push refused. Force-push (prefer --force-with-lease) only an explicit conventional-type branch (feat/, fix/, chore/, docs/, refactor/, perf/, test/, ci/, build/, release/)."
  for ref in "${refs[@]}"; do
    dst="${ref#+}"
    dst="${dst##*:}"
    dst="${dst#refs/heads/}"
    [[ "$dst" == main ]] && block "a force push to main is forbidden (CLAUDE.md, Never)."
    [[ "$dst" =~ ^(feat|fix|chore|docs|refactor|perf|test|ci|build|release)/ ]] ||
      block "force push of '$dst' refused. Force-push (prefer --force-with-lease) only an explicit conventional-type branch (feat/, fix/, chore/, docs/, refactor/, perf/, test/, ci/, build/, release/)."
  done
}

# A delete carrying a recursive and a force flag, in any spelling or order,
# unless every path it names sits under /tmp. Each simple command of a
# compound line is judged on its own.
recursive_forced_delete() {
  local segment word recursive force path outside
  while IFS= read -r segment; do
    set -f
    # shellcheck disable=SC2086 # word splitting is the tokenizer here
    set -- $segment
    set +f
    word=""
    while [[ $# -gt 0 ]]; do
      word="${1//[\"\'\\]/}"
      shift
      [[ "$word" == rm || "$word" == */rm ]] && break
    done
    [[ "${word:-}" == rm || "${word:-}" == */rm ]] || continue
    recursive=0 force=0 outside=0 path=0
    for word in "$@"; do
      case "$word" in
        --recursive) recursive=1 ;;
        --force) force=1 ;;
        --*) ;;
        -*)
          [[ "$word" == *[rR]* ]] && recursive=1
          [[ "$word" == *f* ]] && force=1
          ;;
        *)
          path=1
          word="${word//[\"\'\\]/}"
          if [[ ! ("$word" == /tmp/* || "$word" == /private/tmp/*) || "$word" == *..* ]]; then
            outside=1
          fi
          ;;
      esac
    done
    if [[ "$recursive" -eq 1 && "$force" -eq 1 && ("$outside" -eq 1 || "$path" -eq 0) ]]; then
      return 0
    fi
  done <<<"${cmd//[;&|()\`]/$'\n'}"
  return 1
}

if recursive_forced_delete; then
  block "a recursive forced delete is not allowed. Delete named files with 'git rm' or 'rm <file>', or work under /tmp. A worktree goes with 'git worktree remove'."
fi

if grep -qE 'git[[:space:]]+tag[^;|&]*[[:space:]](-d|--delete|-f|--force)([[:space:]]|$)' <<<"$cmd" ||
  grep -qE 'gh[[:space:]]+release[[:space:]]+delete' <<<"$cmd"; then
  block "a release tag or release is never deleted or moved; supersede it with the next patch version (.claude/memory/never-delete-tags.md)."
fi

while IFS= read -r segment; do
  check_push "$segment"
done < <(simple_commands "$cmd")

if grep -qE '(^|[;&|[:space:]])(git[[:space:]]+rm|rm)[^;|&]*(LICENSE|CLAUDE\.md|AGENTS\.md)([[:space:]]|$|["'"'"';&|])' <<<"$cmd"; then
  block "LICENSE (MIT), CLAUDE.md and AGENTS.md (the working discipline) are never deleted."
fi

if grep -qiE '(^|[;&|[:space:]])dropdb[[:space:]]|drop[[:space:]]+(database|schema)[[:space:]]|(docker|podman)([[:space:]]+|-)compose[^;|&]*[[:space:]]down[^;|&]*([[:space:]]-v([[:space:]]|$)|--volumes)|(docker|podman)[[:space:]]+volume[[:space:]]+(rm|prune)' <<<"$cmd"; then
  block "this drops a database or its volume. Schema changes are forward migrations (/db-migration); to reset your local database use 'laravel migrate:fresh' without --force."
fi

if grep -qE '(laravel|cargo[[:space:]]+run[^;|&]*--|/app)[^;|&]*[[:space:]]migrate(:fresh)?[^;|&]*--force' <<<"$cmd"; then
  block "'migrate --force' is the production path (it skips the confirmation). A session runs migrations against the local database only, without --force."
fi

if grep -qE '(^|[;&|[:space:]])cargo[[:space:]]+publish' <<<"$cmd"; then
  block "OpenCash is an application (publish = false); nothing is published to crates.io."
fi

if grep -qE 'git[[:space:]]+(commit|push)[^;|&]*[[:space:]]--no-verify|git[[:space:]]+commit[^;|&]*[[:space:]]-n([[:space:]]|$)' <<<"$cmd"; then
  block "--no-verify skips the gates. Fix the failure instead (.claude/rules/testing.md)."
fi

if grep -qE '(commit|tag)\.gpgsign[[:space:]]*=?[[:space:]]*(false|0|no|off)|--no-gpg-sign|--no-sign([[:space:]]|$)' <<<"$cmd"; then
  block "every commit and tag is signed; never turn signing off (.claude/memory/signed-commits-only.md)."
fi

if grep -qE 'gh[[:space:]]+pr[[:space:]]+merge[^;|&]*--admin' <<<"$cmd"; then
  block "never merge with --admin; arm auto-merge with 'gh pr merge <n> --auto' and let the required checks decide (.claude/memory/pr-auto-merge.md)."
fi

exit 0
