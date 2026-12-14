#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
#
# Claude Code PreToolUse hook (matcher: Bash). Blocks destructive commands:
#   - a recursive forced delete outside /tmp
#   - a force push touching main, a bare force push, deleting main on a
#     remote, a mirror push, and deleting or moving a pushed release tag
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

read_payload || exit 0
cmd="$(field '.tool_input.command')"
[[ -n "$cmd" ]] || exit 0

block() {
  echo "BLOCKED: $1" >&2
  exit 2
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

if grep -qE 'git[[:space:]]+push[^;|&]*([[:space:]]:(refs/heads/)?main([[:space:]]|$)|--delete[^;|&]*[[:space:]]main([[:space:]]|$)|[[:space:]]-d[[:space:]][^;|&]*main([[:space:]]|$)|--mirror)' <<<"$cmd"; then
  block "deleting main on a remote, or a mirror push, is forbidden (CLAUDE.md, Never)."
fi

if grep -qE 'git[[:space:]]+push[^;|&]*(--delete|[[:space:]]-d[[:space:]]|[[:space:]]:refs/tags/|[[:space:]]:v[0-9])[^;|&]*v[0-9]+\.[0-9]+' <<<"$cmd" ||
  grep -qE 'git[[:space:]]+tag[^;|&]*[[:space:]](-d|--delete|-f|--force)([[:space:]]|$)' <<<"$cmd" ||
  grep -qE 'gh[[:space:]]+release[[:space:]]+delete' <<<"$cmd"; then
  block "a release tag or release is never deleted or moved; supersede it with the next patch version (.claude/memory/never-delete-tags.md)."
fi

if grep -qE 'git[[:space:]]+push[^;|&]*(--force([^-]|$)|--force-with-lease|[[:space:]]-f([[:space:]]|$)|[[:space:]]\+[[:alnum:]])' <<<"$cmd"; then
  if grep -qE '(^|[[:space:]:/+])main([[:space:]]|$|["'"'"';&|])' <<<"$cmd"; then
    block "a force push touching main is forbidden (CLAUDE.md, Never)."
  fi
  if ! grep -qE '(feat|fix|chore|docs|refactor|perf|test|ci|build|release)/' <<<"$cmd"; then
    block "bare force push refused. Force-push (prefer --force-with-lease) only an explicit conventional-type branch (feat/, fix/, chore/, docs/, refactor/, perf/, test/, ci/, build/, release/)."
  fi
fi

if grep -qE '(^|[;&|[:space:]])(git[[:space:]]+rm|rm)[^;|&]*(LICENSE|CLAUDE\.md|AGENTS\.md)([[:space:]]|$|["'"'"';&|])' <<<"$cmd"; then
  block "LICENSE (AGPL-3.0-only), CLAUDE.md and AGENTS.md (the working discipline) are never deleted."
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
