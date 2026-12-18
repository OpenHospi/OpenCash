#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Validates every ISO 20022 test fixture of crates/opencash-bank against the
# schema of the message version its namespace names: the camt.053 statements
# the reader takes and the pain.001 payment files the writer makes. A
# fixture is synthetic and built to the published formats; this proves the
# schema takes it, so a test never rests on a fixture the schema refuses.
# No specification governs this: our own design.
#
#   scripts/checks/iso20022-fixtures.sh          validate, with the XSDs from
#                                                the full vendor caches or
#                                                .vendor-cache/iso20022-xsd/
#   scripts/checks/iso20022-fixtures.sh --fetch  fetch only the XSDs first into
#                                                .vendor-cache/iso20022-xsd/,
#                                                each checked against its sha256
#   scripts/checks/iso20022-fixtures.sh --key    print the sha256 of every XSD,
#                                                a cache key
#
# The URL and sha256 of each XSD come from the PROVENANCE.md of its source,
# which scripts/vendor/bank-formats.sh and scripts/vendor/payment-formats.sh
# write.
#
# Exit 0 when every fixture validates, 1 when one does not, 2 when an XSD is
# missing or fails its sha256.
#
# Requires: xmllint (libxml2); curl and shasum or sha256sum for --fetch.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
fixtures="$root/crates/opencash-bank/tests/fixtures"
# Each version with the vendored source that pins its XSD.
versions=(camt.053.001.02 camt.053.001.08 pain.001.001.03 pain.001.001.09)
source_of() {
  case "$1" in
    camt.*) echo bank-formats ;;
    pain.*) echo payment-formats ;;
  esac
}
# The XSDs alone, apart from the full caches, so scripts/checks/versions.sh
# never sees a partial tree.
fetched="$root/.vendor-cache/iso20022-xsd"

die() { echo "iso20022-fixtures: $*" >&2; exit 2; }

# The sha256 and URL the PROVENANCE.md of its source records for the XSD of
# version $1.
pinned() {
  awk -v file="iso20022/$1.xsd" '
    index($0, "- `" file "` sha256 `") == 1 {
      split($0, parts, "`"); url = $0
      sub(/.*from </, "", url); sub(/>.*/, "", url)
      print parts[4], url; exit
    }' "$root/docs/specs/$(source_of "$1")/PROVENANCE.md"
}

# The XSD of version $1: the full vendor cache where it exists, otherwise
# the fetched copy.
schema() {
  local full
  full="$root/.vendor-cache/$(source_of "$1")/iso20022/$1.xsd"
  if [[ -f "$full" ]]; then echo "$full"; else echo "$fetched/$1.xsd"; fi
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
    mkdir -p "$fetched"
    for version in "${versions[@]}"; do
      read -r sha url <<< "$(pinned "$version")"
      [[ -n "$sha" && -n "$url" ]] || die "$(source_of "$version")/PROVENANCE.md names no $version.xsd"
      target="$fetched/$version.xsd"
      [[ -f "$target" && "$(sha256 "$target")" == "$sha" ]] && continue
      curl -fsSL --proto '=https' --max-time 60 -A "opencash-check" -o "$target.part" "$url" || die "download of $url failed"
      [[ "$(sha256 "$target.part")" == "$sha" ]] || { rm -f "$target.part"; die "$url does not hash to $sha"; }
      mv "$target.part" "$target"
    done
    ;;
  "") ;;
  *) die "usage: scripts/checks/iso20022-fixtures.sh [--fetch|--key]" ;;
esac

command -v xmllint >/dev/null || die "xmllint is not installed"
for version in "${versions[@]}"; do
  read -r sha _ <<< "$(pinned "$version")"
  xsd="$(schema "$version")"
  [[ -f "$xsd" ]] || die "run with --fetch, or run scripts/vendor/$(source_of "$version").sh"
  [[ "$(sha256 "$xsd")" == "$sha" ]] || die "$version.xsd does not hash to $sha"
done

failures=0
while IFS= read -r -d '' fixture; do
  version="$(grep -oE 'camt\.053\.001\.0[28]|pain\.001\.001\.0[39]' "$fixture" | head -n 1)"
  if [[ -z "$version" ]]; then
    echo "iso20022-fixtures: $fixture names no camt.053.001.02, camt.053.001.08, pain.001.001.03 or pain.001.001.09 namespace" >&2
    failures=$((failures + 1))
    continue
  fi
  xmllint --noout --nonet --schema "$(schema "$version")" "$fixture" 2>&1 || failures=$((failures + 1))
done < <(find "$fixtures" -name '*.xml' -print0 | sort -z)
exit $((failures > 0))
