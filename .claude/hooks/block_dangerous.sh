#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
#
# Claude Code PreToolUse hook (matcher: Bash). Blocks destructive commands:
#   - a recursive forced delete outside /tmp
#   - a force push to main, a force push of anything but a conventional-type
#     branch, deleting main on a remote, a mirror push, and deleting or
#     moving a pushed release tag, and deleting a release or a tag ref
#     through the GitHub API (`gh release delete`, `gh api -X DELETE`)
#   - deleting LICENSE, CLAUDE.md or AGENTS.md
#   - dropping a database, schema or database volume, `migrate --force` and
#     `migrate:fresh --force` (production paths), and `cargo publish` (the
#     crate is private)
#   - skipping the gates with --no-verify, and `gh pr merge --admin`
#   - an unsigned commit or tag: commit.gpgsign or tag.gpgsign set to false,
#     --no-gpg-sign or --no-sign
#
# Every check judges the words of the simple commands that would run
# (simple_commands in lib.sh), so a heredoc body or a quoted argument that
# only mentions a refused command passes.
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
  # A push.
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
  expect 2 'sudo git push -f origin main'
  expect 2 "echo \"\$(git push -f origin main)\""
  expect 0 'git push --force-with-lease origin fix/x && git log origin/main..HEAD'
  expect 0 'git rebase origin/main && git push --force-with-lease -u origin feat/y'
  expect 0 'git push -u origin docs/z'
  expect 0 'git push -u origin docs/z 2>&1'
  expect 0 'git push --force-with-lease -u origin fix/x 2>&1 | tail -3'
  expect 2 'git push --force origin main 2>&1'
  expect 2 'git push -f origin some-branch 2> /tmp/err'
  expect 0 'git push --force-with-lease origin feat/x >/dev/null 2>&1'
  expect 0 'git push --force-with-lease -u origin fix/x 2>/tmp/err'
  expect 0 'git push --force-with-lease origin fix/x > push.log 2>&1 && tail push.log'
  expect 2 'git push --force origin main >/dev/null 2>&1'
  expect 2 'git push -f origin some-branch 2>/tmp/err'
  expect 0 'git push origin main'
  expect 0 $'gh issue create --body-file - <<\'EOF\'\nRun git push --force origin main to see it refused.\nEOF'
  expect 0 $'cat > body.md <<EOF\ngit push -f origin main; git push origin --delete main\nEOF\ngh pr edit 1 --body-file body.md'
  expect 0 'gh pr create --body "never run git push --force origin main"'
  expect 0 'echo done # git push -f origin main'
  # A recursive forced delete.
  expect 2 "rm $rf src"
  expect 2 "rm -r -f src"
  expect 2 "rm --recursive --force src"
  expect 2 "find . -name x -exec rm $rf {} +"
  expect 2 "rm $rf /tmp/../src"
  expect 2 "bash -c 'rm $rf src'"
  expect 2 "python3 -c \"import os; os.system('rm $rf src')\""
  expect 2 "bash <<< \"rm $rf src\""
  expect 2 $'cat <<EOF\n$(rm '"$rf"$' src)\nEOF'
  expect 2 $'cat <<< x\nrm '"$rf"$' src'
  expect 0 "rm $rf /tmp/scratch"
  expect 0 "gh issue comment 1 --body 'rm $rf src is refused'"
  expect 0 $'cat > notes.md <<\'EOF\'\nrm '"$rf"$' src and $(rm '"$rf"$' src)\nEOF'
  # A protected file.
  expect 2 'rm LICENSE'
  expect 2 'git rm CLAUDE.md'
  expect 2 'rm -f ./docs/../AGENTS.md'
  expect 0 'git commit -m "explain why rm LICENSE is refused"'
  expect 0 $'cat > x.md <<EOF\ngit rm AGENTS.md\nEOF'
  # A release tag or release.
  expect 2 'git tag -d v0.1.0'
  expect 2 'git tag --delete v0.1.0'
  expect 2 'git tag -f v0.1.0'
  expect 2 'git tag -fa v0.1.0 -m x'
  expect 2 'gh release delete v0.1.0 --yes'
  expect 0 'git tag -s v0.2.0 -m "never git tag -d v0.1.0"'
  expect 0 'git tag -l'
  expect 0 $'gh issue create --body-file - <<EOF\ngit tag -d v0.1.0 and gh release delete v0.1.0\nEOF'
  expect 2 'gh api -X DELETE repos/OpenHospi/OpenCash/releases/123'
  expect 2 'gh api -XDELETE /repos/{owner}/{repo}/releases/123'
  expect 2 'gh api --method delete repos/{owner}/{repo}/releases/assets/9'
  expect 2 'gh api --method=DELETE repos/{owner}/{repo}/git/refs/tags/v0.1.0'
  expect 2 'gh api repos/{owner}/{repo}/git/refs/tags/v0.1.0 -X Delete'
  expect 2 'gh api -iX DELETE repos/{owner}/{repo}/git/refs/tags/v0.1.0'
  expect 0 'gh api repos/{owner}/{repo}/releases/latest'
  expect 0 'gh api -X DELETE repos/{owner}/{repo}/git/refs/heads/fix/x'
  expect 0 'gh pr comment 1 --body "gh api -X DELETE repos/o/r/releases/1 is refused"'
  expect 0 $'gh issue create --body-file - <<EOF\ngh api --method DELETE repos/o/r/git/refs/tags/v1\nEOF'
  # A database, schema or database volume.
  expect 2 'dropdb opencash'
  expect 2 'psql -c "DROP DATABASE opencash"'
  expect 2 'echo "drop schema public cascade;" | psql opencash'
  expect 2 $'psql opencash <<SQL\nDROP DATABASE opencash;\nSQL'
  expect 2 'docker compose down -v'
  expect 2 'docker compose -f compose.yml down --volumes'
  expect 2 'docker-compose down -v'
  expect 2 'docker volume rm opencash_db'
  expect 2 'podman volume prune'
  expect 0 'docker compose down'
  expect 0 'gh pr create --body "never DROP DATABASE; never dropdb; never docker volume rm"'
  expect 0 $'gh issue create --body-file - <<EOF\npsql -c "DROP SCHEMA public"; docker compose down -v\nEOF'
  # migrate --force.
  expect 2 'laravel migrate --force'
  expect 2 'laravel migrate:fresh --force'
  expect 2 'cargo run -- migrate --force'
  expect 2 './target/release/app migrate:fresh --force'
  expect 0 'laravel migrate:fresh'
  expect 0 'git commit -m "never run laravel migrate --force"'
  # cargo publish.
  expect 2 'cargo publish'
  expect 2 'cargo +stable publish --dry-run'
  expect 0 'gh pr comment 1 --body "cargo publish is refused"'
  # --no-verify.
  expect 2 'git commit --no-verify -m x'
  expect 2 'git commit -n -m x'
  expect 2 'git commit -anm x'
  expect 2 'git push --no-verify -u origin fix/x'
  expect 0 'git commit -m "never pass --no-verify or -n"'
  expect 0 'git commit -m -n'
  expect 0 $'cat > x.md <<EOF\ngit commit --no-verify\nEOF'
  # Signing turned off.
  expect 2 'git -c commit.gpgsign=false commit -m x'
  expect 2 'git config commit.gpgsign false'
  expect 2 'git config --global tag.gpgSign=off'
  expect 2 'git config --unset commit.gpgsign'
  expect 2 'git commit --no-gpg-sign -m x'
  expect 2 'git tag --no-sign v0.2.0'
  expect 0 'git config commit.gpgsign true'
  expect 0 'git commit -m "never set commit.gpgsign=false or pass --no-gpg-sign"'
  expect 0 $'gh issue create --body-file - <<EOF\ngit config commit.gpgsign false; git tag --no-sign v1\nEOF'
  # gh pr merge --admin.
  expect 2 'gh pr merge 1 --admin'
  expect 2 'gh pr merge 1 --squash --admin'
  expect 0 'gh pr merge 1 --auto'
  expect 0 'gh pr comment 1 --body "never gh pr merge --admin"'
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

no_verify="--no-verify skips the gates. Fix the failure instead (.claude/rules/testing.md)."
unsigned="every commit and tag is signed; never turn signing off (.claude/memory/signed-commits-only.md)."
release_tag="a release tag or release is never deleted or moved; supersede it with the next patch version (.claude/memory/never-delete-tags.md)."
drops="this drops a database or its volume. Schema changes are forward migrations (/db-migration); to reset your local database use 'laravel migrate:fresh' without --force."

# Whether $1 is a value git reads as false.
git_false() {
  case "$(tr '[:upper:]' '[:lower:]' <<<"$1")" in
  false | no | off | 0 | "") return 0 ;;
  *) return 1 ;;
  esac
}

# Whether $1 is commit.gpgsign or tag.gpgsign, in any case.
gpgsign_key() {
  [[ "$(tr '[:upper:]' '[:lower:]' <<<"$1")" =~ ^(commit|tag)\.gpgsign$ ]]
}

# Each check below reads one simple command from the array w of length n,
# from the word at index $1 (the one after the command word).

# A delete carrying a recursive and a force flag, in any spelling or order,
# unless every path it names sits under /tmp; and any delete of LICENSE,
# CLAUDE.md or AGENTS.md.
check_rm() {
  local j recursive=0 force=0 outside=0 path=0 x
  for ((j = $1; j < n; j++)); do
    x="${w[j]}"
    case "$x" in
    --recursive) recursive=1 ;;
    --force) force=1 ;;
    --*) ;;
    -*)
      [[ "$x" == *[rR]* ]] && recursive=1
      [[ "$x" == *f* ]] && force=1
      ;;
    *)
      path=1
      [[ "$x" =~ (LICENSE|CLAUDE\.md|AGENTS\.md)$ ]] &&
        block "LICENSE (MIT), CLAUDE.md and AGENTS.md (the working discipline) are never deleted."
      if [[ ! ("$x" == /tmp/* || "$x" == /private/tmp/*) || "$x" == *..* ]]; then
        outside=1
      fi
      ;;
    esac
  done
  if ((recursive && force && (outside || !path))); then
    block "a recursive forced delete is not allowed. Delete named files with 'git rm' or 'rm <file>', or work under /tmp. A worktree goes with 'git worktree remove'."
  fi
  return 0
}

# A git push that deletes main, mirrors, deletes a release tag, or
# force-pushes anything but a conventional-type branch. Only the refspecs
# decide: a word elsewhere on the line, such as origin/main in a later git
# log, does not.
check_push() {
  local -a refs=()
  local k=$1 force=0 delete=0 a ref dst remote="" options=1
  while ((k < n)); do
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
      [[ "${dst#refs/tags/}" =~ ^v[0-9]+\.[0-9]+ ]] && block "$release_tag"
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

# git commit -n in any option cluster. An option that takes a value (-m, -F)
# takes the rest of its cluster, or the next word, so `-m -n` is a message.
check_commit() {
  local j x k ch
  for ((j = $1; j < n; j++)); do
    x="${w[j]}"
    case "$x" in
    --) break ;;
    -m | -F | -C | -c | -t | --message | --file | --reuse-message | --reedit-message | --template | --author | --date | --fixup | --squash | --trailer | --cleanup)
      j=$((j + 1))
      ;;
    --*) ;;
    -*)
      for ((k = 1; k < ${#x}; k++)); do
        ch="${x:k:1}"
        [[ "$ch" == n ]] && block "$no_verify"
        if [[ "$ch" == [mFCct] ]]; then
          ((k + 1 == ${#x})) && j=$((j + 1))
          break
        fi
        [[ "$ch" == [uS] ]] && break
      done
      ;;
    esac
  done
  return 0
}

# git tag -d or -f in any option cluster, read as check_commit reads one.
check_tag() {
  local j x k ch
  for ((j = $1; j < n; j++)); do
    x="${w[j]}"
    case "$x" in
    --) break ;;
    --delete | --force) block "$release_tag" ;;
    -m | -F | -u | --message | --file | --local-user | --cleanup | --contains | --no-contains | --points-at | --merged | --no-merged)
      j=$((j + 1))
      ;;
    --*) ;;
    -*)
      for ((k = 1; k < ${#x}; k++)); do
        ch="${x:k:1}"
        [[ "$ch" == [df] ]] && block "$release_tag"
        if [[ "$ch" == [mFu] ]]; then
          ((k + 1 == ${#x})) && j=$((j + 1))
          break
        fi
      done
      ;;
    esac
  done
  return 0
}

# git config that sets commit.gpgsign or tag.gpgsign to false, or unsets it.
check_config() {
  local j x unset=0
  for ((j = $1; j < n; j++)); do
    x="${w[j]}"
    case "$x" in
    --unset | --unset-all | unset) unset=1 ;;
    *=*) gpgsign_key "${x%%=*}" && git_false "${x#*=}" && block "$unsigned" ;;
    *)
      if gpgsign_key "$x"; then
        ((unset)) && block "$unsigned"
        ((j + 1 < n)) && git_false "${w[j + 1]}" && block "$unsigned"
      fi
      ;;
    esac
  done
  return 0
}

check_git() {
  local j=$1 x
  for ((x = j; x < n; x++)); do
    [[ "${w[x]}" == --no-verify ]] && block "$no_verify"
  done
  while ((j < n)) && [[ "${w[j]}" == -* ]]; do
    case "${w[j]}" in
    -c)
      x="${w[j + 1]:-}"
      gpgsign_key "${x%%=*}" && git_false "${x#*=}" && block "$unsigned"
      j=$((j + 2))
      ;;
    -C | --git-dir | --work-tree | --namespace | --exec-path | --config-env) j=$((j + 2)) ;;
    *) j=$((j + 1)) ;;
    esac
  done
  x="${w[j]:-}"
  j=$((j + 1))
  case "$x" in
  push) check_push "$j" ;;
  commit) check_commit "$j" ;;
  tag) check_tag "$j" ;;
  config) check_config "$j" ;;
  esac
  return 0
}

# A gh api call with the DELETE method, in any spelling of the flag, on a
# release, a release asset or a tag ref.
check_gh_api() {
  local j x method="" endpoint=0
  for ((j = $1; j < n; j++)); do
    x="${w[j]}"
    case "$x" in
    --method) method="${w[j + 1]:-}" && j=$((j + 1)) ;;
    --method=*) method="${x#*=}" ;;
    -f | -F | -H | -p | -q | -t | --field | --raw-field | --header | --preview | --jq | --template | --input | --cache | --hostname) j=$((j + 1)) ;;
    --*) ;;
    -*X*)
      [[ "$x" =~ ^-[a-zA-Z]*X=?(.*)$ ]] || continue
      method="${BASH_REMATCH[1]}"
      [[ -z "$method" ]] && method="${w[j + 1]:-}" && j=$((j + 1))
      ;;
    -*) ;;
    *) [[ "$x" =~ (^|/)(releases|git/refs/tags)(/|$) ]] && endpoint=1 ;;
    esac
  done
  if ((endpoint)) && [[ "$(tr '[:upper:]' '[:lower:]' <<<"$method")" == delete ]]; then
    block "$release_tag"
  fi
  return 0
}

# gh release delete, gh api DELETE on a release or tag, and gh pr merge
# --admin, by the first two words of the gh command that are not options.
check_gh() {
  local j=$1 x
  local -a sub=()
  for ((; j < n && ${#sub[@]} < 2; j++)); do
    x="${w[j]}"
    case "$x" in
    -R | --repo) j=$((j + 1)) ;;
    -*) ;;
    *) sub+=("$x") ;;
    esac
  done
  [[ "${sub[0]:-}" == release && "${sub[1]:-}" == delete* ]] && block "$release_tag"
  [[ "${sub[0]:-}" == api ]] && check_gh_api "$1"
  if [[ "${sub[0]:-}" == pr && "${sub[1]:-}" == merge ]]; then
    for ((; j < n; j++)); do
      [[ "${w[j]}" == --admin || "${w[j]}" == --admin=* ]] &&
        block "never merge with --admin; arm auto-merge with 'gh pr merge <n> --auto' and let the required checks decide (.claude/memory/pr-auto-merge.md)."
    done
  fi
  return 0
}

# A migrate command of the app (laravel, cargo run, the built binary) with
# --force.
check_migrate() {
  local j migrate=0
  for ((j = $1; j < n; j++)); do
    [[ "${w[j]}" =~ ^migrate(:|$) ]] && migrate=1
    if ((migrate)) && [[ "${w[j]}" == --force* ]]; then
      block "'migrate --force' is the production path (it skips the confirmation). A session runs migrations against the local database only, without --force."
    fi
  done
  return 0
}

check_cargo() {
  local j
  for ((j = $1; j < n; j++)); do
    case "${w[j]}" in
    -Z | -C | --config | --color) j=$((j + 1)) ;;
    +* | -*) ;;
    publish) block "OpenCash is an application (publish = false); nothing is published to crates.io." ;;
    run)
      check_migrate "$((j + 1))"
      return 0
      ;;
    *) return 0 ;;
    esac
  done
  return 0
}

# compose down with its volumes.
check_compose_down() {
  local j down=0
  for ((j = $1; j < n; j++)); do
    [[ "${w[j]}" == down ]] && down=1
    if ((down)) && [[ "${w[j]}" == --volumes* || "${w[j]}" =~ ^-[a-z]*v[a-z]*$ ]]; then
      block "$drops"
    fi
  done
  return 0
}

# docker or podman: compose down with its volumes, volume rm or prune.
check_container() {
  local next="${w[$1 + 1]:-}"
  case "${w[$1]:-}" in
  compose) check_compose_down "$(($1 + 1))" ;;
  volume) [[ "$next" == rm || "$next" == prune ]] && block "$drops" ;;
  esac
  return 0
}

# Runs every check over the simple command $1, words joined by \x1f. A
# command word may sit anywhere (sudo git, xargs rm, find -exec rm); a word
# holding whitespace is an argument (a message, a body), never a command.
check_segment() {
  local -a w=()
  local n i x
  IFS=$'\x1f' read -r -a w <<<"$1"
  n=${#w[@]}
  for ((i = 0; i < n; i++)); do
    x="${w[i]}"
    case "$x" in
    --no-gpg-sign | --no-sign) block "$unsigned" ;;
    *[[:space:]]*) continue ;;
    */app) check_migrate "$((i + 1))" ;;
    esac
    case "${x##*/}" in
    rm) check_rm "$((i + 1))" ;;
    git) check_git "$((i + 1))" ;;
    gh) check_gh "$((i + 1))" ;;
    cargo) check_cargo "$((i + 1))" ;;
    laravel) check_migrate "$((i + 1))" ;;
    dropdb) block "$drops" ;;
    docker | podman) check_container "$((i + 1))" ;;
    docker-compose | podman-compose) check_compose_down "$((i + 1))" ;;
    esac
  done
  return 0
}

segments=()
while IFS= read -r segment; do
  segments+=("$segment")
  check_segment "$segment"
done < <(simple_commands "$cmd")

# SQL is data a SQL client or an interpreter runs: DROP DATABASE counts in
# every command of a line that runs psql (echo ... | psql, a heredoc), and in
# the command of an interpreter itself.
sql_client=0
for segment in ${segments[@]+"${segments[@]}"}; do
  [[ "$segment" =~ (^|$'\x1f'|/)(psql|pgcli|usql)($'\x1f'|$) ]] && sql_client=1
done
for segment in ${segments[@]+"${segments[@]}"}; do
  if ((sql_client)) || [[ "$segment" =~ (^|$'\x1f'|/)(python[0-9.]*|node|perl|ruby|php)($'\x1f'|$) ]]; then
    grep -qiE 'drop[[:space:]]+(database|schema)([[:space:]]|$)' <<<"${segment//$'\x1f'/ }" && block "$drops"
  fi
done

exit 0
