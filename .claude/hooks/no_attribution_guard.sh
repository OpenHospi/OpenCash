#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
#
# Claude Code PreToolUse hook (matcher: Bash).
# Blocks a `git commit`, `git tag`, `gh pr|issue create|edit|comment|review` or
# `gh release create|edit` BEFORE it runs when the command text, or a message
# file it names (-F, --file, --body-file), carries AI or Claude attribution
# (CLAUDE.md hard rule, .claude/memory/no-ai-attribution.md).
#
# Exit 2 blocks the call and returns stderr to Claude; exit 0 allows it.

set -euo pipefail
# shellcheck source-path=SCRIPTDIR source=lib.sh
source "$(dirname "$0")/lib.sh"

read_payload || exit 0
cmd="$(field '.tool_input.command')"
[[ -n "$cmd" ]] || exit 0

grep -qiE 'git[[:space:]]+([^;&|]*[[:space:]])?(commit|tag)|gh[[:space:]]+(pr|issue|release)[[:space:]]+(create|edit|comment|review)' <<<"$cmd" || exit 0

pattern='co-authored-by:.*(claude|anthropic|copilot|openai|chatgpt|gemini|\[bot\])|generated[[:space:]]+(with|by)[[:space:]]+.*(claude|copilot|chatgpt|gemini)|claude\.com/claude-code|noreply@anthropic\.com|🤖|assisted-by:|ai-assisted|anthropic[[:space:]]+claude'

if grep -qiE "$pattern" <<<"$cmd"; then
  echo "BLOCKED: this command carries AI/Claude attribution (a Co-Authored-By trailer, a 'Generated with' line, a robot emoji, an ai-assisted label). Remove every such line and retry; commit, PR, issue and release text describe only the change (CLAUDE.md, Never)." >&2
  exit 2
fi

cwd="$(field '.cwd')"
while IFS= read -r file; do
  [[ -n "$file" ]] || continue
  [[ "$file" == /* ]] || file="${cwd:-${CLAUDE_PROJECT_DIR:-.}}/$file"
  [[ -f "$file" ]] || continue
  if grep -qiE "$pattern" "$file"; then
    echo "BLOCKED: $file carries AI/Claude attribution. Remove it and retry (CLAUDE.md, Never)." >&2
    exit 2
  fi
done < <(grep -oE '(-F|--file|--body-file)[[:space:]=]+[^[:space:];&|]+' <<<"$cmd" | sed -E 's/^(-F|--file|--body-file)[[:space:]=]+//' | tr -d "\"'")

exit 0
