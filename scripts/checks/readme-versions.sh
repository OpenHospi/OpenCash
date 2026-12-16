#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# README version guard: the versions the README shows in its badges and its
# stack table agree with what the repository pins and installs. A minor
# bump (a Dependabot pull request included) fails until the README moves
# with it; a patch bump passes, because the README shows major.minor.
# No specification governs this: our own design.
#
#   scripts/checks/readme-versions.sh             check the tree
#   scripts/checks/readme-versions.sh --self-test prove a stale README is refused
#
# Sources: rust-toolchain.toml, .node-version, Cargo.lock (laravel-rust),
# package-lock.json (the installed npm versions) and the PostgreSQL image of
# .github/actions/postgres-tls/action.yml.
#
# Exit 0 when the README agrees, 1 naming each stale entry, 2 on a usage
# error.
#
# Requires: jq, awk, sed.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

minor() { cut -d. -f1-2 <<< "$1"; }
major() { cut -d. -f1 <<< "$1"; }

# The version package-lock.json installs for the npm package $2 in tree $1.
npm_version() {
  jq -r --arg p "node_modules/$2" '.packages[$p].version // empty' "$1/package-lock.json"
}

check() {
  local dir="$1" failures=0 readme="$1/README.md"
  local rust node laravel react inertia typescript tailwind viteplus postgres
  need() {
    grep -qF -- "$2" "$readme" || {
      printf 'readme-versions: README.md does not show %s as %s\n' "$1" "$2" >&2
      failures=$((failures + 1))
    }
  }
  rust="$(sed -nE 's/^[[:space:]]*channel[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' "$dir/rust-toolchain.toml")"
  node="$(tr -d '[:space:]v' < "$dir/.node-version")"
  laravel="$(awk '/^name = "laravel-rust"$/ { getline; gsub(/version = |"/, ""); print; exit }' "$dir/Cargo.lock")"
  react="$(npm_version "$dir" react)"
  inertia="$(npm_version "$dir" @inertiajs/react)"
  typescript="$(npm_version "$dir" typescript)"
  tailwind="$(npm_version "$dir" tailwindcss)"
  viteplus="$(npm_version "$dir" vite-plus)"
  postgres="$(sed -nE 's#.*IMAGE: (mirror\.gcr\.io/library/)?postgres:([0-9]+)@.*#\2#p' "$dir/.github/actions/postgres-tls/action.yml")"

  local v
  for v in rust node laravel react inertia typescript tailwind viteplus postgres; do
    [[ -n "${!v}" ]] || {
      printf 'readme-versions: could not read the %s version from its source\n' "$v" >&2
      return 1
    }
  done

  need "Rust" "badge/Rust-$(minor "$rust")-"
  need "Rust" "Rust $rust, edition"
  need "Node.js" "badge/Node.js-$node-"
  need "Laravel for Rust" "badge/Laravel%20for%20Rust-$(minor "$laravel")%20beta-"
  need "Laravel for Rust" "\`laravel-rust\` $(minor "$laravel"), beta"
  need "Inertia" "badge/Inertia-$(major "$inertia")-"
  need "Inertia" "Inertia $(major "$inertia"),"
  need "React" "badge/React-$(minor "$react")-"
  need "React" "React $(minor "$react"),"
  need "TypeScript" "badge/TypeScript-$(minor "$typescript")-"
  need "TypeScript" "TypeScript $(minor "$typescript"),"
  need "Tailwind CSS" "badge/Tailwind%20CSS-$(minor "$tailwind")-"
  need "Tailwind CSS" "Tailwind CSS $(minor "$tailwind") "
  need "Vite Plus" "badge/Vite%20Plus-$(minor "$viteplus")-"
  need "Vite Plus" "Vite Plus $(minor "$viteplus") ("
  need "PostgreSQL" "badge/PostgreSQL-$postgres-"
  need "PostgreSQL" "($postgres in CI,"

  if ((failures > 0)); then
    echo "readme-versions: update README.md to the pinned versions." >&2
    return 1
  fi
  echo "readme-versions: OK, the README shows the pinned versions."
}

self_test() {
  local work tree f
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  tree="$work/repo"
  mkdir -p "$tree/.github/actions/postgres-tls"
  for f in README.md rust-toolchain.toml .node-version Cargo.lock package-lock.json .github/actions/postgres-tls/action.yml; do
    cp "$root/$f" "$tree/$f"
  done
  fail() {
    echo "readme-versions: self-test FAILED: $*" >&2
    exit 1
  }
  check "$tree" > /dev/null 2>&1 || fail "the current tree was refused"
  jq '.packages["node_modules/typescript"].version = "99.1.0"' "$root/package-lock.json" > "$tree/package-lock.json"
  check "$tree" > /dev/null 2> "$work/err" && fail "a stale TypeScript version passed"
  grep -q 'TypeScript' "$work/err" || fail "the refusal did not name TypeScript"
  cp "$root/package-lock.json" "$tree/package-lock.json"
  jq '.packages["node_modules/typescript"].version |= (split(".") | .[2] = "999" | join("."))' "$root/package-lock.json" > "$tree/package-lock.json"
  check "$tree" > /dev/null 2>&1 || fail "a patch bump was refused"
  cp "$root/package-lock.json" "$tree/package-lock.json"
  printf '[toolchain]\nchannel = "1.999.0"\n' > "$tree/rust-toolchain.toml"
  check "$tree" > /dev/null 2>&1 && fail "a stale Rust version passed"
  echo "readme-versions: self-test OK (a stale minor refused by name, a patch bump passed)."
}

case "${1:-}" in
  "") check "$root" ;;
  --self-test) self_test ;;
  *)
    echo "usage: scripts/checks/readme-versions.sh [--self-test]" >&2
    exit 2
    ;;
esac
