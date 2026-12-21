#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Released-migration guard: every migration in the newest release tag
# (vX.Y.Z), and every file such a migration loads with include_str! or
# include_bytes! (the RGS data under database/rgs/), is in the working tree
# byte for byte. laravel-rust 0.4 migrations.md, "Changing a migration that
# has run": migrate tracks a migration by name only, so an edited one never
# runs on a database that ran it; a schema change is a new migration.
#
#   scripts/checks/released-migrations.sh              against the newest tag
#   scripts/checks/released-migrations.sh --self-test
#
# The tags must be in the checkout; a shallow CI checkout fetches them first.
# Exit 0 when every released file is unchanged, 1 naming each changed or
# missing file, 2 on a usage error or when no release tag is found.

set -euo pipefail

# The files of release $2 that the tree at $1 must keep: the migrations and
# what they include, as repository paths.
released_files() {
  local tree="$1" tag="$2" file rel dir
  while IFS= read -r file; do
    echo "$file"
    while IFS= read -r rel; do
      dir="$(dirname "$file")"
      rel="${rel#./}"
      while [[ "$rel" == ../* ]]; do
        rel="${rel#../}"
        dir="$(dirname "$dir")"
      done
      echo "$dir/$rel"
    done < <(git -C "$tree" show "$tag:$file" |
      grep -oE 'include_(str|bytes)!\("[^"]+"\)' | sed -E 's/^[^"]*"([^"]+)".*$/\1/' || true)
  done < <(git -C "$tree" ls-tree -r --name-only "$tag" -- database/migrations | grep '\.rs$' || true)
}

check() {
  local tree="$1" tag file changed=()
  tag="$(git -C "$tree" tag -l 'v*' | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -V | tail -n 1 || true)"
  if [[ -z "$tag" ]]; then
    echo "released-migrations: no release tag vX.Y.Z in the checkout; fetch the tags first." >&2
    return 2
  fi
  while IFS= read -r file; do
    if [[ ! -f "$tree/$file" ]]; then
      changed+=("$file (missing)")
    elif [[ "$(git -C "$tree" rev-parse "$tag:$file")" != "$(git -C "$tree" hash-object -- "$file")" ]]; then
      changed+=("$file")
    fi
  done < <(released_files "$tree" "$tag" | sort -u)
  if ((${#changed[@]})); then
    echo "released-migrations: $tag shipped these files, and the branch changes them:" >&2
    printf '  %s\n' "${changed[@]}" >&2
    echo "restore them from $tag and make the change a new migration (laravel make:migration, /db-migration)." >&2
    return 1
  fi
  echo "released-migrations: OK, every migration of $tag and the data it loads is unchanged."
}

self_test() {
  local work tree
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  tree="$work/repo"
  fail() {
    echo "released-migrations: self-test FAILED: $*" >&2
    exit 1
  }
  git init -q "$tree"
  git -C "$tree" config user.email test@example.invalid
  git -C "$tree" config user.name test
  git -C "$tree" config commit.gpgsign false
  git -C "$tree" config tag.gpgsign false
  git -C "$tree" config core.hooksPath /dev/null
  check "$tree" >/dev/null 2>&1 && fail "a checkout without a release tag passed"
  mkdir -p "$tree/database/migrations" "$tree/database/rgs"
  printf 'pub fn a() {}\n' >"$tree/database/migrations/2026_01_01_000000_a.rs"
  printf 'let c = include_str!("../rgs/codes.csv");\n' >"$tree/database/migrations/2026_01_01_000001_b.rs"
  printf 'code\n' >"$tree/database/rgs/codes.csv"
  git -C "$tree" add -A
  git -C "$tree" commit -q -m one
  git -C "$tree" tag v0.9.0
  printf 'pub fn old() {}\n' >"$tree/database/migrations/2026_01_01_000000_a.rs"
  git -C "$tree" commit -q -am two
  git -C "$tree" tag v0.10.0
  git -C "$tree" tag v0.11.0-rc.1
  check "$tree" >/dev/null 2>&1 || fail "an unchanged tree was refused (the newest tag is v0.10.0, not v0.9.0 or a pre-release)"
  printf 'pub fn c() {}\n' >"$tree/database/migrations/2026_02_01_000000_c.rs"
  check "$tree" >/dev/null 2>&1 || fail "a new migration was refused"
  printf 'pub fn edited() {}\n' >"$tree/database/migrations/2026_01_01_000000_a.rs"
  check "$tree" >/dev/null 2>"$work/err" && fail "an edited migration passed"
  grep -q '2026_01_01_000000_a.rs' "$work/err" || fail "the refusal did not name the edited migration"
  git -C "$tree" checkout -q -- .
  rm "$tree/database/migrations/2026_01_01_000001_b.rs"
  check "$tree" >/dev/null 2>"$work/err" && fail "a removed migration passed"
  grep -q '000001_b.rs (missing)' "$work/err" || fail "the refusal did not name the missing migration"
  git -C "$tree" checkout -q -- .
  printf 'other\n' >"$tree/database/rgs/codes.csv"
  check "$tree" >/dev/null 2>"$work/err" && fail "edited data a released migration loads passed"
  grep -q 'database/rgs/codes.csv' "$work/err" || fail "the refusal did not name the data file"
  echo "released-migrations: self-test OK (the newest vX.Y.Z tag read, a new migration passed, an edited or removed migration and edited loaded data refused by name)."
}

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
case "${1:-}" in
  "") check "$root" ;;
  --self-test) self_test ;;
  *)
    echo "usage: $0 [--self-test]" >&2
    exit 2
    ;;
esac
