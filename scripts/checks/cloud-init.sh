#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Checks the two Hetzner cloud-init files, the app server's
# deploy/hetzner/cloud-init.yaml and the OpenBao server's
# deploy/hetzner/openbao/cloud-init.yaml: each parses, stays within 28 KiB, 4 KiB
# under the 32 KiB that Hetzner accepts as user data (Hetzner Cloud API,
# "Create a Server" and "Rebuild a Server from an Image", user_data); every
# script is already in the packed archive, so the next one needs the room. The
# archive is xz, which packs the scripts about a tenth smaller than gzip; the xz
# that GNU tar -J calls comes with cloud-init on Ubuntu 26.04, as CI checks. The
# files.tar.xz each writes holds its root/ byte for byte, a link in root/ as
# the file it points to, with the sha256 its runcmd checks, and every script in
# it passes shellcheck at severity=style. `cloud-init schema` checks them where
# cloud-init is installed; CI runs it in an Ubuntu 26.04 container
# (.github/workflows/ci.yml). No specification governs the rest: our own design.
#
# Usage:
#   scripts/checks/cloud-init.sh           check
#   scripts/checks/cloud-init.sh --write   pack each root/ into its file again
# Requires: yq (mikefarah, v4), tar, xz, base64, shellcheck.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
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

# Checks, or with --write first packs, one server: its cloud-init file, its root/ and the
# first-boot script its runcmd starts.
server() {
  local file="$1" tree="$2" first_boot="$3" work="$tmp/$4" size pinned
  install -d "$work"
  if [[ $mode == --write ]]; then
    # A copy with the modes and owner the server gets, whatever the checkout's umask, and each
    # link as the file it points to.
    cp -R -L "$tree" "$work/tree"
    find "$work/tree" -type d -exec chmod 755 {} +
    find "$work/tree" -type f -perm -u+x -exec chmod 755 {} +
    find "$work/tree" -type f ! -perm -u+x -exec chmod 644 {} +
    (cd "$work/tree" && find . -type f | LC_ALL=C sort) >"$work/list"
    if [[ $(tar --version) == *GNU* ]]; then
      owner=(--owner=0 --group=0 --numeric-owner)
    else
      owner=(--uid 0 --gid 0 --uname root --gname root)
    fi
    COPYFILE_DISABLE=1 tar -cf - --format ustar "${owner[@]}" -C "$work/tree" -T "$work/list" | xz -9e >"$work/files.tar.xz"
    {
      sed '/^  # BEGIN files/,$d' "$file"
      echo "  # BEGIN files: scripts/checks/cloud-init.sh --write writes the rest of this file from root/."
      echo "  - path: /var/lib/opencash-setup/files.tar.xz"
      echo "    encoding: b64"
      printf '    content: %s\n\n' "$(base64 <"$work/files.tar.xz" | tr -d '\n')"
      echo "runcmd:"
      printf "  - [bash, -c, 'set -e; cd /var/lib/opencash-setup; echo \"%s  files.tar.xz\" | sha256sum -c --strict --quiet; tar -xJf files.tar.xz -C / --no-same-owner; /usr/local/sbin/%s']\n" \
        "$(sha256 "$work/files.tar.xz")" "$first_boot"
    } >"$work/cloud-init.yaml"
    mv "$work/cloud-init.yaml" "$file"
  fi

  [[ "$(head -n 1 "$file")" == "#cloud-config" ]] || fail "$file does not start with #cloud-config"
  size="$(wc -c <"$file" | tr -d ' ')"
  ((size <= limit)) || fail "$file is $size bytes, over the $limit kept as its limit"
  yq -e '.write_files | length > 0' "$file" >/dev/null || fail "$file does not parse or writes no files"
  [[ $(yq '.runcmd[0][2]' "$file") == *"/usr/local/sbin/$first_boot" ]] || fail "$file does not start $first_boot"

  yq '.write_files[] | select(.path == "/var/lib/opencash-setup/files.tar.xz") | .content' "$file" |
    base64 -d >"$work/packed.tar.xz" 2>/dev/null || true
  pinned="$(yq '.runcmd[0][2]' "$file" | grep -oE '[0-9a-f]{64}' || true)"
  [[ $pinned == "$(sha256 "$work/packed.tar.xz")" ]] || fail "$file: runcmd does not pin the sha256 of files.tar.xz"
  install -d "$work/packed"
  if xz -dc "$work/packed.tar.xz" 2>/dev/null | tar -xf - -C "$work/packed" 2>/dev/null; then
    # diff follows the links in root/, so a shared file is compared by its content.
    diff -r "$work/packed" "$tree" >&2 || fail "$file: files.tar.xz is not ${tree#"$root/"}; run scripts/checks/cloud-init.sh --write"
    [[ -x $work/packed/usr/local/sbin/$first_boot ]] || fail "$file: no $first_boot in files.tar.xz"
    while IFS= read -r script; do
      [[ -x $script ]] || fail "${script#"$work/packed"} is not executable"
      shellcheck --severity=style --shell=bash "$script" || fail "${script#"$work/packed"} is not shellcheck-clean"
    done < <(find "$work/packed/usr/local/sbin" -type f)
  else
    fail "$file writes no readable files.tar.xz"
  fi

  if command -v cloud-init >/dev/null; then
    cloud-init schema --config-file "$file" || fail "cloud-init schema refuses $file"
  fi
  echo "cloud-init: $file, $size bytes, $(find -L "$tree" -type f | wc -l | tr -d ' ') files as in ${tree#"$root/"}"
}

mode="${1:-}"
server "$root/deploy/hetzner/cloud-init.yaml" "$root/deploy/hetzner/root" opencash-first-boot app
server "$root/deploy/hetzner/openbao/cloud-init.yaml" "$root/deploy/hetzner/openbao/root" opencash-bao-first-boot openbao

((failures == 0)) || exit 1
