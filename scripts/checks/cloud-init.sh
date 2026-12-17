#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Checks deploy/hetzner/cloud-init.yaml: it parses, it fits the 32 KiB that
# Hetzner accepts as user data (Hetzner Cloud API, "Create a Server" and
# "Rebuild a Server from an Image", user_data), every script it writes
# passes shellcheck at severity=style, and `cloud-init schema` accepts it
# where cloud-init is installed. No specification governs the rest: our own
# design.
#
# Usage: scripts/checks/cloud-init.sh [file]
# Requires: yq (mikefarah, v4), shellcheck.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
file="${1:-$root/deploy/hetzner/cloud-init.yaml}"
limit=32768
failures=0
fail() {
  printf 'cloud-init: %s\n' "$*" >&2
  failures=$((failures + 1))
}

[[ "$(head -n 1 "$file")" == "#cloud-config" ]] || fail "$file does not start with #cloud-config"
size="$(wc -c <"$file" | tr -d ' ')"
((size <= limit)) || fail "$file is $size bytes, over the $limit Hetzner accepts"
yq -e '.write_files | length > 0' "$file" >/dev/null || fail "$file does not parse or writes no files"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
count="$(yq '.write_files | length' "$file")"
scripts=0
for ((i = 0; i < count; i++)); do
  content="$(yq ".write_files[$i].content" "$file")"
  [[ "$content" == "#!/bin/bash"* ]] || continue
  path="$(yq ".write_files[$i].path" "$file")"
  printf '%s\n' "$content" >"$tmp/$(basename "$path")"
  shellcheck --severity=style --shell=bash "$tmp/$(basename "$path")" || fail "$path is not shellcheck-clean"
  scripts=$((scripts + 1))
done
((scripts > 0)) || fail "$file writes no script, so nothing was shellchecked"

if command -v cloud-init >/dev/null; then
  cloud-init schema --config-file "$file" || fail "cloud-init schema refuses $file"
fi

((failures == 0)) || exit 1
echo "cloud-init: $file, $size bytes, $scripts scripts clean"
