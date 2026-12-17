#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Checks deploy/hetzner/cloud-init.yaml: it parses, it stays within 28 KiB, 4 KiB
# under the 32 KiB that Hetzner accepts as user data (Hetzner Cloud API,
# "Create a Server" and "Rebuild a Server from an Image", user_data); every
# script is already in the packed archive, so the next one needs the room. The
# files.tar.gz it writes holds deploy/hetzner/root/ byte for byte with the
# sha256 its runcmd checks, and every script in it passes shellcheck at
# severity=style. `cloud-init schema` checks it where cloud-init is installed;
# CI runs it in an Ubuntu 26.04 container (.github/workflows/ci.yml).
# No specification governs the rest: our own design.
#
# Usage:
#   scripts/checks/cloud-init.sh           check
#   scripts/checks/cloud-init.sh --write   pack deploy/hetzner/root/ into the file again
# Requires: yq (mikefarah, v4), tar, gzip, base64, shellcheck.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
file="$root/deploy/hetzner/cloud-init.yaml"
tree="$root/deploy/hetzner/root"
limit=$((28 * 1024))
failures=0
fail() {
  printf 'cloud-init: %s\n' "$*" >&2
  failures=$((failures + 1))
}
sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

if [[ ${1:-} == --write ]]; then
  # A copy with the modes and owner the server gets, whatever the checkout's umask.
  cp -R "$tree" "$tmp/tree"
  find "$tmp/tree" -type d -exec chmod 755 {} +
  find "$tmp/tree" -type f -perm -u+x -exec chmod 755 {} +
  find "$tmp/tree" -type f ! -perm -u+x -exec chmod 644 {} +
  (cd "$tmp/tree" && find . -type f | LC_ALL=C sort) >"$tmp/list"
  if [[ $(tar --version) == *GNU* ]]; then
    owner=(--owner=0 --group=0 --numeric-owner)
  else
    owner=(--uid 0 --gid 0 --uname root --gname root)
  fi
  COPYFILE_DISABLE=1 tar -cf - --format ustar "${owner[@]}" -C "$tmp/tree" -T "$tmp/list" | gzip -9 -n >"$tmp/files.tar.gz"
  {
    sed '/^  # BEGIN files/,$d' "$file"
    echo "  # BEGIN files: scripts/checks/cloud-init.sh --write writes the rest of this file from root/."
    echo "  - path: /var/lib/opencash-setup/files.tar.gz"
    echo "    encoding: b64"
    printf '    content: %s\n\n' "$(base64 <"$tmp/files.tar.gz" | tr -d '\n')"
    echo "runcmd:"
    printf "  - [bash, -c, 'set -e; cd /var/lib/opencash-setup; echo \"%s  files.tar.gz\" | sha256sum -c --strict --quiet; tar -xzf files.tar.gz -C / --no-same-owner; /usr/local/sbin/opencash-first-boot']\n" \
      "$(sha256 "$tmp/files.tar.gz")"
  } >"$tmp/cloud-init.yaml"
  mv "$tmp/cloud-init.yaml" "$file"
fi

[[ "$(head -n 1 "$file")" == "#cloud-config" ]] || fail "$file does not start with #cloud-config"
size="$(wc -c <"$file" | tr -d ' ')"
((size <= limit)) || fail "$file is $size bytes, over the $limit kept as its limit"
yq -e '.write_files | length > 0' "$file" >/dev/null || fail "$file does not parse or writes no files"

yq '.write_files[] | select(.path == "/var/lib/opencash-setup/files.tar.gz") | .content' "$file" |
  base64 -d >"$tmp/files.tar.gz" 2>/dev/null || true
pinned="$(yq '.runcmd[0][2]' "$file" | grep -oE '[0-9a-f]{64}' || true)"
[[ $pinned == "$(sha256 "$tmp/files.tar.gz")" ]] || fail "runcmd does not pin the sha256 of files.tar.gz"
install -d "$tmp/packed"
if tar -xzf "$tmp/files.tar.gz" -C "$tmp/packed" 2>/dev/null; then
  diff -r "$tmp/packed" "$tree" >&2 || fail "files.tar.gz is not deploy/hetzner/root/; run scripts/checks/cloud-init.sh --write"
  while IFS= read -r script; do
    [[ -x $script ]] || fail "${script#"$tmp/packed"} is not executable"
    shellcheck --severity=style --shell=bash "$script" || fail "${script#"$tmp/packed"} is not shellcheck-clean"
  done < <(find "$tmp/packed/usr/local/sbin" -type f)
else
  fail "$file writes no readable files.tar.gz"
fi

if command -v cloud-init >/dev/null; then
  cloud-init schema --config-file "$file" || fail "cloud-init schema refuses $file"
fi

((failures == 0)) || exit 1
echo "cloud-init: $file, $size bytes, $(find "$tree" -type f | wc -l | tr -d ' ') files as in deploy/hetzner/root/"
