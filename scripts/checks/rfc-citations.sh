#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# Citation guard for the RFCs. Every RFC that src/, docs/ARCHITECTURE.md,
# .claude/agents/ or .claude/rules/ cites, as "RFC NNNN" or "rfcNNNN", must
# be vendored as docs/specs/rfc/rfcNNNN.txt, so a citation never names a
# document the repository does not hold. A draft named with a suffix ("RFC 6265bis") is
# not an RFC and is not matched. It runs offline. No specification governs
# this: our own design (.claude/rules/vendored-inputs.md), ported from the
# SMART on openEHR launcher. src/ and docs/ARCHITECTURE.md must exist;
# .claude/agents/ and .claude/rules/ are read when present.
#
#   scripts/checks/rfc-citations.sh              check the tree
#   scripts/checks/rfc-citations.sh --self-test  prove the check refuses an
#                                                unvendored citation
#
# Exit 0 when every cited RFC is vendored, 1 naming each citation that is
# not, 2 on a usage error.
#
# Requires: grep, sed, sort.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
dest="docs/specs/rfc"
pattern='(^|[^A-Za-z0-9])(RFC|rfc) ?[0-9]{4,5}([^A-Za-z0-9]|$)'
required=(src docs/ARCHITECTURE.md)
optional=(.claude/agents .claude/rules)

check() {
  local dir="$1" failures=0 hit location number path
  local -a scanned=()
  cd "$dir"
  for path in "${required[@]}"; do
    [[ -e "$path" ]] || {
      echo "rfc-citations: $path is missing" >&2
      return 1
    }
    scanned+=("$path")
  done
  for path in "${optional[@]}"; do
    [[ -e "$path" ]] && scanned+=("$path")
  done
  while IFS= read -r hit; do
    location="${hit%%:*}:$(cut -d: -f2 <<< "$hit")"
    while IFS= read -r number; do
      if [[ ! -f "$dest/rfc$number.txt" ]]; then
        printf 'rfc-citations: %s cites RFC %s, which is not vendored as %s/rfc%s.txt\n' \
          "$location" "$number" "$dest" "$number" >&2
        failures=$((failures + 1))
      fi
    done < <(cut -d: -f3- <<< "$hit" | LC_ALL=C grep -oE "$pattern" | LC_ALL=C sed -E 's/[^0-9]//g' | sort -u)
  done < <(LC_ALL=C grep -rnE "$pattern" "${scanned[@]}" || true)

  if [[ "$failures" -gt 0 ]]; then
    printf 'rfc-citations: %s citation(s) of an unvendored RFC; add a row to docs/VERSIONS.md and run scripts/vendor/rfcs.sh\n' "$failures" >&2
    return 1
  fi
  echo "rfc-citations: OK, every RFC cited in ${scanned[*]} is vendored under $dest."
}

self_test() {
  local work copy
  work="$(mktemp -d)"
  # shellcheck disable=SC2064 # the path is fixed now, on purpose
  trap "rm -rf '$work'" EXIT
  st_fail() {
    echo "rfc-citations: self-test FAILED: $*" >&2
    exit 1
  }
  fresh() {
    copy="$work/tree"
    rm -rf "$copy"
    mkdir -p "$copy/src" "$copy/docs/specs/rfc"
    printf '// NOTE: RFC 6749 §5.2 and rfc7523 §3; RFC 6265bis is a draft.\n' > "$copy/src/a.rs"
    printf 'See rfc6749 §3.3 and (RFC 7523).\n' > "$copy/docs/ARCHITECTURE.md"
    printf 'x\n' > "$copy/docs/specs/rfc/rfc6749.txt"
    printf 'x\n' > "$copy/docs/specs/rfc/rfc7523.txt"
  }
  refused() {
    local why="$1" expect="$2"
    if (check "$copy") > /dev/null 2> "$work/err"; then
      st_fail "$why passed"
    fi
    grep -qF "$expect" "$work/err" || st_fail "$why was refused without naming $expect: $(cat "$work/err")"
  }

  fresh
  (check "$copy") > /dev/null 2> "$work/err" || st_fail "a tree citing only vendored RFCs was refused: $(cat "$work/err")"

  fresh
  printf '// NOTE: RFC 99999 §1.\n' >> "$copy/src/a.rs"
  refused "an unvendored RFC cited in src/" "src/a.rs:2 cites RFC 99999"

  fresh
  printf '| T0 | rfc9999 §2 |\n' >> "$copy/docs/ARCHITECTURE.md"
  refused "an unvendored RFC cited in the architecture" "docs/ARCHITECTURE.md:2 cites RFC 9999"

  fresh
  mkdir -p "$copy/.claude/rules"
  printf 'Follow RFC 8446 for TLS.\n' > "$copy/.claude/rules/tls.md"
  refused "an unvendored RFC cited in a rule" ".claude/rules/tls.md:1 cites RFC 8446"

  fresh
  rm "$copy/docs/specs/rfc/rfc7523.txt"
  refused "a cited RFC removed from the tree" "cites RFC 7523"

  echo "rfc-citations: self-test OK (a tree citing only vendored RFCs passed, and drafts were ignored; an unvendored citation in src/, the architecture or a rule and a removed RFC were each refused)."
}

case "${1:-}" in
  "") check "$root" ;;
  --self-test) self_test ;;
  *)
    echo "usage: scripts/checks/rfc-citations.sh [--self-test]" >&2
    exit 2
    ;;
esac
