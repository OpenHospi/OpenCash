#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Validates every camt.053 test fixture against the ISO 20022 schema of the
# version its namespace names, from the cache scripts/vendor/bank-formats.sh
# fills. A fixture is synthetic and built to the published formats; this
# proves the schema takes it, so a test of a refusal never rests on a fixture
# the schema refuses.
# No specification governs this: our own design.
#
#   scripts/checks/camt-fixtures.sh
#
# Exit 0 when every fixture validates, 1 when one does not, 2 when the
# schema cache is missing.
#
# Requires: xmllint (libxml2).

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
schemas="$root/.vendor-cache/bank-formats/iso20022"
fixtures="$root/crates/opencash-bank/tests/fixtures"

command -v xmllint >/dev/null || { echo "camt-fixtures: xmllint is not installed" >&2; exit 2; }
for version in 02 08; do
  [[ -f "$schemas/camt.053.001.$version.xsd" ]] || {
    echo "camt-fixtures: run scripts/vendor/bank-formats.sh first" >&2
    exit 2
  }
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
