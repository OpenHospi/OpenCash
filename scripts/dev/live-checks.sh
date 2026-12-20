#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
#
# Runs the opt-in live checks of one provider against its test environment:
#
#   scripts/dev/live-checks.sh mollie
#
# `congressus-journey` runs the browser journey of #995 against the Congressus
# demo (tests/e2e/congressus-demo.spec.ts) on port 8766, the redirect URI the
# demo's app holds; the journey itself picks the CONGRESSUS_TEST_* keys from
# the same environment file.
#
# The checks run under scripts/dev/with-scratch-services.sh, so their database
# and OpenBao are thrown away. They read only their provider's keys from the
# environment file of the main checkout (or of OPENCASH_LIVE_ENV_DIR), which
# holds development and test keys only; the script never reads it. A check
# whose key is missing says so and skips; a Mollie key that is not a test key
# is refused before any request. A provider without checks yet says so and
# exits 0. No specification governs this: our own design.

set -euo pipefail

provider="${1:-}"
root="$(git rev-parse --show-toplevel)"
cd "$root"

case "$provider" in
congressus-journey) ;;
mollie) filter="mollie_live" ;;
congressus) filter="congressus_live" ;;
ponto) filter="ponto_live" ;;
recommand) filter="recommand_live" ;;
*)
  echo "usage: scripts/dev/live-checks.sh mollie|congressus|congressus-journey|ponto|recommand" >&2
  exit 2
  ;;
esac

# The main checkout is the first entry of the worktree list; a worktree has no keys of its own.
main="$(git worktree list --porcelain | sed -n '1s/^worktree //p')"
export OPENCASH_LIVE_ENV_DIR="${OPENCASH_LIVE_ENV_DIR:-$main}"

scratch="$(mktemp -d "${TMPDIR:-/tmp}/opencash-live.XXXXXX")"
if [[ "$provider" = congressus-journey ]]; then
  exec scripts/dev/with-scratch-services.sh "$scratch" -- \
    env E2E_PORT=8766 npx playwright test congressus-demo --project=light --workers=1
fi
exec scripts/dev/with-scratch-services.sh "$scratch" -- \
  cargo test --test it -- --ignored --nocapture --test-threads=1 "$filter"
