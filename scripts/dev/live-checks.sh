#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
#
# Runs the opt-in live checks of one provider against its test environment:
#
#   scripts/dev/live-checks.sh mollie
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
mollie) filter="mollie_live" ;;
congressus) filter="congressus_live" ;;
ponto)
  echo "live-checks: $provider has no live checks yet; it waits for a test environment (#847)."
  exit 0
  ;;
*)
  echo "usage: scripts/dev/live-checks.sh mollie|congressus|ponto" >&2
  exit 2
  ;;
esac

# The main checkout is the first entry of the worktree list; a worktree has no keys of its own.
main="$(git worktree list --porcelain | sed -n '1s/^worktree //p')"
export OPENCASH_LIVE_ENV_DIR="${OPENCASH_LIVE_ENV_DIR:-$main}"

scratch="$(mktemp -d "${TMPDIR:-/tmp}/opencash-live.XXXXXX")"
exec scripts/dev/with-scratch-services.sh "$scratch" -- \
  cargo test --test it -- --ignored --nocapture --test-threads=1 "$filter"
