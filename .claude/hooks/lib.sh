#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
#
# Shared helpers for the Claude Code hooks in this directory. Each hook reads
# the tool-call JSON once and asks this file for the fields it needs. jq is
# preferred; without it a sed fallback reads the one string field asked for.

# Reads the tool-call JSON on stdin into $payload.
read_payload() {
  payload="$(cat)"
}

# Prints the string at the jq path $1 of the tool-call JSON, or nothing.
field() {
  if command -v jq >/dev/null 2>&1; then
    printf '%s' "$payload" | jq -r "$1 // empty" 2>/dev/null || true
  else
    local key="${1##*.}"
    printf '%s' "$payload" | sed -n "s/.*\"$key\"[[:space:]]*:[[:space:]]*\"\\([^\"]*\\)\".*/\\1/p" | head -n 1
  fi
}

# Prints the root of the git checkout holding path $1 (a worktree under
# .claude/worktrees/ counts as its own checkout), else the project root.
checkout_root() {
  local dir
  dir="$(dirname -- "$1")"
  git -C "$dir" rev-parse --show-toplevel 2>/dev/null || printf '%s' "${CLAUDE_PROJECT_DIR:-.}"
}
