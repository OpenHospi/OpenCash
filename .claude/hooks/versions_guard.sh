#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
#
# Claude Code PostToolUse hook (matcher: Edit|Write).
#
# After an edit of package.json, .node-version, rust-toolchain.toml,
# Cargo.toml or docs/VERSIONS.md, checks the pins that repeat each other:
#   - every package.json dependency, devDependency and optionalDependency is
#     an exact version or a caret range on one (1.2.3, ^1.2.3, 1.2.3-rc.1, or
#     an npm: alias to one), never a wider range or a tag; the same for
#     `overrides`. package-lock.json holds the installed version.
#   - .node-version equals the Node.js row of docs/VERSIONS.md
#   - the rust-toolchain.toml channel equals the Rust toolchain row
#   - the Cargo.toml rust-version equals the Rust MSRV row
# Exit 2 feeds the findings back as a correction. docs/VERSIONS.md is the
# single source of truth; scripts/checks/versions.sh holds the CI side.

set -euo pipefail
# shellcheck source-path=SCRIPTDIR source=lib.sh
source "$(dirname "$0")/lib.sh"

read_payload || exit 0
command -v jq >/dev/null 2>&1 || exit 0
file="$(field '.tool_input.file_path')"
[[ -n "$file" ]] || exit 0

case "$(basename -- "$file")" in
package.json | .node-version | rust-toolchain.toml | Cargo.toml | VERSIONS.md) ;;
*) exit 0 ;;
esac
case "$file" in */node_modules/* | */target/*) exit 0 ;; *) ;; esac

root="$(checkout_root "$file")"
findings=""

pkg="$root/package.json"
[[ "$(basename -- "$file")" == package.json ]] && pkg="$file"
if [[ -f "$pkg" ]]; then
  if ! jq -e . "$pkg" >/dev/null 2>&1; then
    findings+=$'\n'"  package.json is not valid JSON"
  else
    exact='^(npm:(@[^/]+/)?[^@]+@)?\^?[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$'
    findings+=$'\n'"$(jq -r --arg re "$exact" '
      [ (.dependencies // {}), (.devDependencies // {}), (.optionalDependencies // {}), (.overrides // {}) ]
      | add // {}
      | to_entries[]
      | select((.value | type) == "string")
      | select((.value | test("^(file:|link:)")) | not)
      | select((.value | test($re)) | not)
      | "  package.json \(.key): \"\(.value)\" is neither an exact version nor a caret range on one"' "$pkg")"
  fi
fi

versions="$root/docs/VERSIONS.md"
# Prints the first version-looking token of the pin cell of the row named $1.
pin() {
  [[ -f "$versions" ]] || return 0
  awk -F'|' -v item="$1" '{ gsub(/^[ \t]+|[ \t]+$/, "", $2) } $2 == item { print $3; exit }' "$versions" |
    grep -oE '[0-9]+\.[0-9]+(\.[0-9]+)?' | head -n 1
}
compare() {
  local label="$1" want="$2" have="$3"
  if [[ -n "$want" && -n "$have" && "$want" != "$have" ]]; then
    findings+=$'\n'"  $label is $have, docs/VERSIONS.md pins $want"
  fi
}

[[ -f "$root/.node-version" ]] && compare ".node-version" "$(pin 'Node.js')" "$(tr -d '[:space:]v' <"$root/.node-version")"
[[ -f "$root/rust-toolchain.toml" ]] && compare "rust-toolchain.toml channel" "$(pin 'Rust toolchain')" \
  "$(sed -nE 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' "$root/rust-toolchain.toml" | head -n 1)"
[[ -f "$root/Cargo.toml" ]] && compare "Cargo.toml rust-version" "$(pin 'Rust MSRV')" \
  "$(sed -nE 's/^[[:space:]]*rust-version[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' "$root/Cargo.toml" | head -n 1)"

findings="$(printf '%s' "$findings" | sed '/^[[:space:]]*$/d')"
if [[ -n "$findings" ]]; then
  echo "versions_guard: the version pins disagree (.claude/rules/ci-cd.md, Supply chain):" >&2
  printf '%s\n' "$findings" >&2
  echo "Use the version you checked on the registry, exact or as a caret range (npm install <pkg>@<version>) and keep docs/VERSIONS.md and the files that repeat it in step." >&2
  exit 2
fi
exit 0
