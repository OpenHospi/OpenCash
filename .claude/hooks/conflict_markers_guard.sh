#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
#
# Claude Code PreToolUse hook (matcher: Bash).
# Blocks a `git commit` (one that runs, not one a heredoc or a quoted
# argument mentions) BEFORE it runs while a staged file of the checkout the
# command runs in holds a merge-conflict marker. It reads the staged blob
# (`git show :<path>`), so what is checked is what would be committed.
#
# Exit 2 blocks; exit 0 allows.

set -euo pipefail
# shellcheck source-path=SCRIPTDIR source=lib.sh
source "$(dirname "$0")/lib.sh"

read_payload || exit 0
cmd="$(field '.tool_input.command')"
[[ -n "$cmd" ]] || exit 0
commits=0
while IFS= read -r segment; do
  [[ "$(git_subcommand "$segment")" == commit ]] && commits=1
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
while IFS= read -r -d '' path; do
  if git -C "$dir" show ":$path" 2>/dev/null | grep -E '^(<{7}( |$)|={7}$|>{7}( |$)|\|{7}( |$))' >/dev/null; then
    echo "conflict marker in staged file: $path" >&2
    found=1
  fi
done < <(git -C "$dir" diff --cached --name-only --diff-filter=ACMR -z)

if [[ "$found" -eq 1 ]]; then
  echo "BLOCKED: a staged file holds an unresolved merge conflict; resolve it before you commit." >&2
  exit 2
fi
exit 0
