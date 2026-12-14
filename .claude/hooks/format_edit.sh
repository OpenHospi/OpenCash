#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
#
# Claude Code PostToolUse hook (matcher: Edit|Write).
#
#   *.rs                      rustfmt on that one file, with the checkout's
#                             rustfmt.toml. Never blocks: a draft that does
#                             not parse yet is normal.
#   *.ts *.tsx *.js *.css ... `vp check --fix <file>` (Vite Plus: format, lint
#                             fixes, type-aware lint). A diagnostic it cannot
#                             fix exits 2, which feeds it back as a correction.
#   *.sh                      shellcheck --severity=style when installed.
#
# Tools run from the root of the checkout that holds the file, so a worktree
# under .claude/worktrees/<name>/ uses its own config and node_modules. A
# missing tool is skipped. Clippy and the TypeScript typecheck are per-change
# gates (`cargo clippy --all-targets`, `npm run types:check`), never per edit:
# both check the whole program.

set -uo pipefail
# shellcheck source-path=SCRIPTDIR source=lib.sh
source "$(dirname "$0")/lib.sh"

read_payload || exit 0
file="$(field '.tool_input.file_path')"
[[ -n "$file" && -f "$file" ]] || exit 0
case "$file" in */node_modules/* | */target/* | */public/build/* | */bootstrap/ssr/* | */docs/specs/*) exit 0 ;; *) ;; esac

root="$(checkout_root "$file")"

case "$file" in
*.rs)
  if command -v rustfmt >/dev/null 2>&1; then
    (cd "$root" && rustfmt --edition 2024 "$file" >/dev/null 2>&1) || true
  fi
  ;;
*.ts | *.tsx | *.mts | *.cts | *.js | *.jsx | *.mjs | *.cjs | *.css | *.json | *.jsonc)
  vp="$root/node_modules/.bin/vp"
  [[ -x "$vp" ]] || exit 0
  if ! out="$(cd "$root" && "$vp" check --fix "$file" 2>&1)"; then
    printf '%s\n' "$out" | head -n 80 >&2
    echo "format_edit: fix the diagnostics above in $file (.claude/rules/inertia-react-ui.md); a suppression needs a written reason." >&2
    exit 2
  fi
  ;;
*.sh)
  if command -v shellcheck >/dev/null 2>&1; then
    if ! out="$(cd "$root" && shellcheck -x --severity=style "$file" 2>&1)"; then
      printf '%s\n' "$out" >&2
      exit 2
    fi
  fi
  ;;
*) ;;
esac
exit 0
