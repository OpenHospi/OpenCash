#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Validates every camt.053 test fixture against the ISO 20022 schema of the
# version its namespace names. A fixture is synthetic and built to the
# published formats; this proves the schema takes it, so a test of a refusal
# never rests on a fixture the schema refuses.
# No specification governs this: our own design.
#
#   scripts/checks/camt-fixtures.sh          validate, with the XSDs from
#                                            .vendor-cache/bank-formats/ or
#                                            .vendor-cache/camt-xsd/
#   scripts/checks/camt-fixtures.sh --fetch  fetch only the two XSDs first into
#                                            .vendor-cache/camt-xsd/, each
#                                            checked against its sha256
#   scripts/checks/camt-fixtures.sh --key    print the two sha256, a cache key
#
# The URL and sha256 of each XSD come from docs/specs/bank-formats/PROVENANCE.md,
# which scripts/vendor/bank-formats.sh writes.
#
# Exit 0 when every fixture validates, 1 when one does not, 2 when an XSD is
# missing or fails its sha256.
#
# Requires: xmllint (libxml2); curl and shasum or sha256sum for --fetch.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# The full bank-formats cache where it exists; otherwise the two XSDs alone,
# apart from it, so scripts/checks/versions.sh never sees a partial tree.
schemas="$root/.vendor-cache/bank-formats/iso20022"
[[ -d "$schemas" ]] || schemas="$root/.vendor-cache/camt-xsd"
fixtures="$root/crates/opencash-bank/tests/fixtures"
provenance="$root/docs/specs/bank-formats/PROVENANCE.md"
versions=(camt.053.001.02 camt.053.001.08)

die() { echo "camt-fixtures: $*" >&2; exit 2; }

# The sha256 and URL PROVENANCE.md records for the XSD of version $1.
pinned() {
  awk -v file="iso20022/$1.xsd" '
    index($0, "- `" file "` sha256 `") == 1 {
      split($0, parts, "`"); url = $0
      sub(/.*from </, "", url); sub(/>.*/, "", url)
      print parts[4], url; exit
    }' "$provenance"
}

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

case "${1:-}" in
  --key)
    for version in "${versions[@]}"; do read -r sha _ <<< "$(pinned "$version")"; printf '%s ' "$sha"; done
    echo
    exit 0
    ;;
  --fetch)
    mkdir -p "$schemas"
    for version in "${versions[@]}"; do
      read -r sha url <<< "$(pinned "$version")"
      [[ -n "$sha" && -n "$url" ]] || die "PROVENANCE.md names no $version.xsd"
      target="$schemas/$version.xsd"
      [[ -f "$target" && "$(sha256 "$target")" == "$sha" ]] && continue
      curl -fsSL --proto '=https' --max-time 60 -A "opencash-check" -o "$target.part" "$url" || die "download of $url failed"
      [[ "$(sha256 "$target.part")" == "$sha" ]] || { rm -f "$target.part"; die "$url does not hash to $sha"; }
      mv "$target.part" "$target"
    done
    ;;
  "") ;;
  *) die "usage: scripts/checks/camt-fixtures.sh [--fetch|--key]" ;;
esac

command -v xmllint >/dev/null || die "xmllint is not installed"
for version in "${versions[@]}"; do
  read -r sha _ <<< "$(pinned "$version")"
  [[ -f "$schemas/$version.xsd" ]] || die "run with --fetch, or run scripts/vendor/bank-formats.sh"
  [[ "$(sha256 "$schemas/$version.xsd")" == "$sha" ]] || die "$version.xsd does not hash to $sha"
done

failures=0
while IFS= read -r -d '' fixture; do
  version="$(grep -oE 'camt\.053\.001\.0[28]' "$fixture" | head -n 1)"
  if [[ -z "$version" ]]; then
    echo "camt-fixtures: $fixture names no camt.053.001.02 or .001.08 namespace" >&2
    failures=$((failures + 1))
    continue
  fi
  xmllint --noout --nonet --schema "$schemas/$version.xsd" "$fixture" 2>&1 || failures=$((failures + 1))
done < <(find "$fixtures" -name '*.xml' -print0 | sort -z)
exit $((failures > 0))
