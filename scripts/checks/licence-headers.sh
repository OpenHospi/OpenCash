#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# The licence-header guard (no specification governs it: our own design).
# Every hand-written first-party file carries an SPDX header in its first ten
# lines: `SPDX-FileCopyrightText: OpenHospi` and an `SPDX-License-Identifier`
# whose expression is one of
#
#   AGPL-3.0-only                 OpenHospi's own work;
#   AGPL-3.0-only AND MIT         a file of the Laravel for Rust skeleton
#                                 (Laravel Holdings Inc.) adapted here;
#   AGPL-3.0-only AND Apache-2.0  tooling adapted from the Cadasto B.V.
#                                 repositories.
#
# A file whose expression names MIT or Apache-2.0 also names the upstream
# holder (Laravel Holdings Inc. or Cadasto B.V.) on a copyright line, so the
# notice the upstream licence requires stays with the file. Files that cannot
# carry a comment (JSON, lockfiles, images), generated files and third-party
# material are annotated in REUSE.toml instead and left out here; `reuse lint`
# in CI covers them.
#
# Usage:
#   scripts/checks/licence-headers.sh              every tracked and new file
#   scripts/checks/licence-headers.sh --self-test
#
# Exit 0 when every file holds, 1 naming each file that does not, 2 on a usage
# error.
set -euo pipefail

# The file kinds that take a comment, by extension or by name.
readonly KINDS='\.(rs|ts|tsx|js|mjs|css|html|sh|ya?ml|toml|md)$|(^|/)(\.editorconfig|\.gitattributes)$'
# Paths REUSE.toml annotates instead, or that carry upstream terms: the
# vendored corpora, the licence texts, the changelog fragments (their text
# moves into CHANGELOG.md), the Code of Conduct (the Contributor Covenant,
# CC-BY-SA-4.0), the assistant instruction files and the shadcn/ui files
# its CLI writes.
readonly SKIPPED='^(docs/specs/|resources/js/components/ui/|resources/js/hooks/(use-mobile|use-highlighted-code)\.ts$|resources/js/lib/highlighter\.tsx$|LICENSES/|LICENSE$|CODE_OF_CONDUCT\.md$|changelog\.d/[^/]+\.(added|changed|deprecated|removed|fixed|security)\.md$|CLAUDE\.md$|AGENTS\.md$|\.claude/|\.agents/|\.idea/)'

# REUSE-IgnoreStart
# check_file <path>: prints a defect line for the file, if any.
check_file() {
  local path="$1" head expr
  head="$(head -n 10 -- "$path")"
  expr="$(sed -n 's/.*SPDX-License-Identifier: \(.*\)$/\1/p' <<<"$head" | head -n 1 | sed -E 's/[[:space:]]*(-->|\*\/)?[[:space:]]*$//')"
  if [[ -z "$expr" ]]; then
    echo "$path: no SPDX-License-Identifier in the first ten lines"
    return
  fi
  case "$expr" in
    "AGPL-3.0-only") ;;
    "AGPL-3.0-only AND MIT")
      grep -qE 'SPDX-FileCopyrightText: (Laravel Holdings Inc\.|shadcn)( |$)' <<<"$head" ||
        echo "$path: names MIT but not its holder, Laravel Holdings Inc. or shadcn"
      ;;
    "AGPL-3.0-only AND Apache-2.0")
      grep -qF 'SPDX-FileCopyrightText: Cadasto B.V.' <<<"$head" ||
        echo "$path: names Apache-2.0 but not its holder, Cadasto B.V."
      ;;
    *) echo "$path: claims '$expr', which is not one of the project's expressions" ;;
  esac
  grep -qF 'SPDX-FileCopyrightText: OpenHospi' <<<"$head" ||
    echo "$path: no 'SPDX-FileCopyrightText: OpenHospi' line"
}

# scan <tree>: every defect of the files git tracks or would track in <tree>.
scan() {
  local tree="$1" path
  while IFS= read -r path; do
    [[ -f "$tree/$path" ]] || continue
    (cd "$tree" && check_file "$path")
  done < <(git -C "$tree" ls-files --cached --others --exclude-standard |
    grep -E "$KINDS" | grep -vE "$SKIPPED" | sort -u)
}

check() {
  local tree="$1" found
  found="$(scan "$tree")"
  if [[ -n "$found" ]]; then
    echo "licence-headers: these files do not carry the project's SPDX header:" >&2
    local -a lines_found
    mapfile -t lines_found <<<"$found"
    printf '  %s\n' "${lines_found[@]}" >&2
    echo "see CONTRIBUTING.md (Licence headers) for the header to add." >&2
    return 1
  fi
  echo "licence-headers: OK, every first-party file carries an SPDX header the project allows."
}

self_test() {
  local work tree
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  tree="$work/repo"
  git init -q "$tree"
  fail() {
    echo "licence-headers: self-test FAILED: $*" >&2
    exit 1
  }
  printf '// SPDX-FileCopyrightText: OpenHospi\n// SPDX-License-Identifier: AGPL-3.0-only\nfn main() {}\n' >"$tree/ours.rs"
  printf '# SPDX-FileCopyrightText: Laravel Holdings Inc.\n# SPDX-FileCopyrightText: OpenHospi\n# SPDX-License-Identifier: AGPL-3.0-only AND MIT\n' >"$tree/Cargo.toml"
  printf '<!-- SPDX-FileCopyrightText: OpenHospi -->\n<!-- SPDX-License-Identifier: AGPL-3.0-only -->\n# Title\n' >"$tree/README.md"
  printf '/* SPDX-FileCopyrightText: OpenHospi */\n/* SPDX-License-Identifier: AGPL-3.0-only */\n' >"$tree/app.css"
  printf -- '- An entry.\n' >"$work/fragment"
  mkdir -p "$tree/changelog.d" "$tree/docs/specs/x"
  cp "$work/fragment" "$tree/changelog.d/1-entry.added.md"
  printf 'upstream text\n' >"$tree/docs/specs/x/spec.md"
  printf '{}\n' >"$tree/package.json"
  check "$tree" >/dev/null 2>&1 || fail "a clean tree was refused: $(scan "$tree")"

  expect_refusal() {
    local name="$1" file="$2" content="$3" want="$4"
    printf '%b' "$content" >"$tree/$file"
    if check "$tree" >/dev/null 2>"$work/err"; then
      fail "$name passed"
    fi
    grep -qF -- "$want" "$work/err" || fail "$name: the refusal did not say '$want': $(cat "$work/err")"
    rm -f "$tree/$file"
  }
  expect_refusal "a file with no header" bare.rs 'fn main() {}\n' "bare.rs: no SPDX-License-Identifier"
  expect_refusal "another licence" gpl.rs '// SPDX-FileCopyrightText: OpenHospi\n// SPDX-License-Identifier: GPL-3.0-or-later\n' "claims 'GPL-3.0-or-later'"
  expect_refusal "MIT without its holder" mit.ts '// SPDX-FileCopyrightText: OpenHospi\n// SPDX-License-Identifier: AGPL-3.0-only AND MIT\n' "not its holder, Laravel Holdings Inc."
  expect_refusal "Apache-2.0 without its holder" tool.sh '# SPDX-FileCopyrightText: OpenHospi\n# SPDX-License-Identifier: AGPL-3.0-only AND Apache-2.0\n' "not its holder, Cadasto B.V."
  expect_refusal "no OpenHospi line" other.md '<!-- SPDX-FileCopyrightText: Someone -->\n<!-- SPDX-License-Identifier: AGPL-3.0-only -->\n' "no 'SPDX-FileCopyrightText: OpenHospi' line"
  expect_refusal "a header past line ten" late.rs '\n\n\n\n\n\n\n\n\n\n// SPDX-FileCopyrightText: OpenHospi\n// SPDX-License-Identifier: AGPL-3.0-only\n' "late.rs: no SPDX-License-Identifier"
  echo "licence-headers: self-test OK (each defect refused by name; fragments, docs/specs/ and JSON skipped)."
}

# REUSE-IgnoreEnd

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
case "$#:${1:-}" in
  0:) check "$root" ;;
  1:--self-test) self_test ;;
  *)
    sed -n '/^# Usage:/,/^$/p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
    ;;
esac
