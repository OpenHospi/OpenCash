#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Validates every camt.053 test fixture against the ISO 20022 schema of its
# version, from the cache scripts/vendor/bank-formats.sh fills. A fixture is
# synthetic and built to the published formats; this proves the schema takes
# it, so a test of a refusal never rests on a fixture the schema refuses.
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
for version in 02 08; do
  [[ -d "$fixtures/v$version" ]] || continue
  for fixture in "$fixtures/v$version"/*.xml; do
    xmllint --noout --nonet --schema "$schemas/camt.053.001.$version.xsd" "$fixture" 2>&1 || failures=$((failures + 1))
  done
done
exit $((failures > 0))
