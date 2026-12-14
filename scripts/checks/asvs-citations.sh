#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# Citation guard for OWASP ASVS. Every ASVS id that src/,
# docs/ARCHITECTURE.md, .claude/agents/ or .claude/rules/ cites must exist in
# the vendored 5.0.0 text under docs/specs/owasp-asvs/5.0/en/, so a citation
# never names a requirement the standard does not define. It reads:
#
#   - "ASVS 5.0 1.3.6", "ASVS 5.0.0 12.3.1, 12.3.2", "ASVS 5.0 13.2.4 and
#     13.2.5": a requirement, each id of the list, also across a line break;
#   - "ASVS 5.0 V13.4": a section; "ASVS V8" or "ASVS 5.0 V1, V4": a chapter;
#   - "v5.0.0-1.2.5": the versioned form ASVS 5.0.0 itself recommends.
#
# A section or requirement id cited without the edition ("ASVS 3.5.1") is
# refused, because ASVS renumbers between editions (0x03-What-is-the-ASVS.md,
# "Requirement identifiers"). It runs offline. No specification governs
# this: our own design (.claude/rules/vendored-inputs.md), ported from the
# SMART on openEHR launcher. src/ and docs/ARCHITECTURE.md must exist;
# .claude/agents/ and .claude/rules/ are read when present.
#
#   scripts/checks/asvs-citations.sh              check the tree
#   scripts/checks/asvs-citations.sh --self-test  prove the check refuses a
#                                                 citation of an unknown id
#
# Exit 0 when every citation names an id of the vendored text, 1 naming each
# citation that does not, 2 on a usage error.
#
# Requires: grep, sed, awk, sort.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
dest="docs/specs/owasp-asvs/5.0/en"
required=(src docs/ARCHITECTURE.md)
optional=(.claude/agents .claude/rules)

# Prints every chapter, section and requirement id the vendored text defines,
# without the V prefix, one per line.
catalogue() {
  local -a chapters=("$dest"/0x[12][0-9]-V*.md)
  [[ -f "${chapters[0]}" ]] || {
    echo "asvs-citations: no chapter under $dest; run scripts/vendor/owasp-asvs.sh" >&2
    return 1
  }
  {
    LC_ALL=C sed -nE 's/^# V([0-9]+) .*/\1/p' "${chapters[@]}"
    LC_ALL=C sed -nE 's/^## V([0-9]+\.[0-9]+) .*/\1/p' "${chapters[@]}"
    LC_ALL=C sed -nE 's/^\| \*\*([0-9]+\.[0-9]+\.[0-9]+)\*\* \|.*/\1/p' "${chapters[@]}"
  } | sort -u
}

# Reads the catalogue, then each scanned file; prints "file:line<TAB>id<TAB>
# edition" for every citation, edition 1 when the citation names 5.0.
citations() {
  awk '
    function strip(t) {
      sub(/^[[:space:]]*(\/\/+|\*+|#+|>+)?[[:space:]]*/, "", t)
      return t
    }
    function emit(line, id, edition) {
      printf "%s:%d\t%s\t%d\n", name, line, id, edition
    }
    function scan(i, s, limit, at, rest, edition, sep) {
      s = body[i] " " strip(body[i + 1])
      limit = length(body[i])
      at = 0
      while (match(substr(s, at + 1), /(^|[^A-Za-z0-9])ASVS([^A-Za-z0-9]|$)/)) {
        at += RSTART + (substr(s, at + RSTART, 1) == "A" ? 0 : 1)
        if (at > limit) break
        rest = substr(s, at + 4)
        at += 3
        edition = 0
        if (match(rest, /^[[:space:]]+5\.0\.0/) || (match(rest, /^[[:space:]]+5\.0/) && substr(rest, RLENGTH + 1) !~ /^\.?[0-9]/)) {
          edition = 1
          rest = substr(rest, RLENGTH + 1)
        }
        sep = "^[[:space:]]+"
        while (match(rest, sep "(V[0-9]+(\\.[0-9]+)*|[0-9]+\\.[0-9]+(\\.[0-9]+)*)")) {
          id = substr(rest, 1, RLENGTH)
          rest = substr(rest, RLENGTH + 1)
          sub(/^.*[^V0-9.]/, "", id)
          emit(i, id, edition)
          sep = "^(,|,? and)[[:space:]]+"
        }
      }
      s = body[i]
      while (match(s, /v5\.0\.0-[0-9]+\.[0-9]+\.[0-9]+/)) {
        emit(i, substr(s, RSTART + 7, RLENGTH - 7), 1)
        s = substr(s, RSTART + RLENGTH)
      }
    }
    function flush(i) {
      for (i = 1; i <= count; i++) scan(i)
      delete body
      count = 0
    }
    FNR == 1 { flush(); name = FILENAME }
    { body[++count] = $0 }
    END { flush() }
  ' "$@"
}

check() {
  local dir="$1" failures=0 known location id edition bare path
  local -a scanned=()
  cd "$dir"
  for path in "${required[@]}"; do
    [[ -e "$path" ]] || {
      echo "asvs-citations: $path is missing" >&2
      return 1
    }
    scanned+=("$path")
  done
  for path in "${optional[@]}"; do
    [[ -e "$path" ]] && scanned+=("$path")
  done
  known="$(catalogue)" || return 1
  while IFS=$'\t' read -r location id edition; do
    bare="${id#V}"
    if ! grep -qxF "$bare" <<< "$known"; then
      printf 'asvs-citations: %s cites ASVS %s, which ASVS 5.0.0 (%s) does not define\n' \
        "$location" "$id" "$dest" >&2
      failures=$((failures + 1))
    elif [[ "$edition" = 0 && "$bare" = *.* ]]; then
      printf 'asvs-citations: %s cites ASVS %s without the edition; write "ASVS 5.0 %s"\n' \
        "$location" "$id" "$id" >&2
      failures=$((failures + 1))
    fi
  done < <(files=()
    while IFS= read -r path; do files+=("$path"); done < <(LC_ALL=C grep -rlE 'ASVS|v5\.0\.0-' "${scanned[@]}" | LC_ALL=C sort || true)
    [[ "${#files[@]}" -eq 0 ]] || citations "${files[@]}")

  if [[ "$failures" -gt 0 ]]; then
    printf 'asvs-citations: %s citation(s) that ASVS 5.0.0 does not back; read %s and cite the id it gives\n' "$failures" "$dest" >&2
    return 1
  fi
  echo "asvs-citations: OK, every ASVS id cited in ${scanned[*]} is defined by $dest."
}

self_test() {
  local work copy
  work="$(mktemp -d)"
  # shellcheck disable=SC2064 # the path is fixed now, on purpose
  trap "rm -rf '$work'" EXIT
  st_fail() {
    echo "asvs-citations: self-test FAILED: $*" >&2
    exit 1
  }
  fresh() {
    copy="$work/tree"
    rm -rf "$copy"
    mkdir -p "$copy/src" "$copy/docs" "$copy/.claude/agents" "$copy/.claude/rules" "$copy/$dest"
    cat > "$copy/$dest/0x13-V4-API.md" << 'MD'
# V4 API and Web Service

## V4.1 Generic Web Service Security

| # | Description | Level |
| :---: | :--- | :---: |
| **4.1.1** | Verify one. | 1 |
| **4.1.2** | Verify two. | 2 |
MD
    printf '// NOTE: OWASP ASVS 5.0 4.1.1 (content type); ASVS 5.0 and the BCP.\n' > "$copy/src/a.rs"
    printf 'See ASVS 5.0.0 4.1.1, 4.1.2 and the\nASVS 5.0\n4.1.2 row; v5.0.0-4.1.1.\n' > "$copy/docs/ARCHITECTURE.md"
    printf 'Chapters: ASVS V4; section ASVS 5.0 V4.1.\n' > "$copy/.claude/agents/r.md"
    printf 'Nothing cited.\n' > "$copy/.claude/rules/x.md"
  }
  refused() {
    local why="$1" expect="$2"
    if (check "$copy") > /dev/null 2> "$work/err"; then
      st_fail "$why passed"
    fi
    grep -qF "$expect" "$work/err" || st_fail "$why was refused without naming $expect: $(cat "$work/err")"
  }

  fresh
  (check "$copy") > /dev/null 2> "$work/err" || st_fail "a tree citing only defined ids was refused: $(cat "$work/err")"

  fresh
  printf '// NOTE: OWASP ASVS 5.0 4.1.9 (none such).\n' >> "$copy/src/a.rs"
  refused "an undefined requirement in src/" "src/a.rs:2 cites ASVS 4.1.9"

  fresh
  printf 'Also ASVS 5.0 4.1.1, 4.1.3 and 4.1.2.\n' >> "$copy/docs/ARCHITECTURE.md"
  refused "an undefined id inside a list" "docs/ARCHITECTURE.md:4 cites ASVS 4.1.3"

  fresh
  printf 'Wrapped: OWASP ASVS 5.0\n4.2.1 here.\n' >> "$copy/docs/ARCHITECTURE.md"
  refused "an undefined id across a line break" "docs/ARCHITECTURE.md:4 cites ASVS 4.2.1"

  fresh
  printf 'Section ASVS 5.0 V4.7.\n' >> "$copy/.claude/rules/x.md"
  refused "an undefined section in a rule" ".claude/rules/x.md:2 cites ASVS V4.7"

  fresh
  printf 'Chapter ASVS V18.\n' >> "$copy/.claude/agents/r.md"
  refused "an undefined chapter in an agent" ".claude/agents/r.md:2 cites ASVS V18"

  fresh
  printf 'Versioned v5.0.0-4.4.4.\n' >> "$copy/src/a.rs"
  refused "an undefined versioned id" "src/a.rs:2 cites ASVS 4.4.4"

  fresh
  printf 'it("checks the origin (ASVS 4.1.1)", () => {});\n' >> "$copy/src/a.rs"
  refused "a requirement cited without the edition" 'write "ASVS 5.0 4.1.1"'

  echo "asvs-citations: self-test OK (a tree citing only defined ids passed; an undefined requirement, list member, wrapped id, section, chapter and versioned id, and an id without its edition, were each refused)."
}

case "${1:-}" in
  "") check "$root" ;;
  --self-test) self_test ;;
  *)
    echo "usage: scripts/checks/asvs-citations.sh [--self-test]" >&2
    exit 2
    ;;
esac
