#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Model-layer guard: no file under src/models/ names the application's HTTP
# layer (`crate::http`), so the models never depend on a handler or a
# middleware. A mail that links to a page lives in src/mail/, which may.
# No specification governs this: our own design.
#
#   scripts/checks/model-layer.sh [root]   the tree at root, default the repo
#   scripts/checks/model-layer.sh --self-test
#
# Exit 0 when no model names the HTTP layer, 1 naming each file and line that
# does.

set -euo pipefail

readonly PATTERN='crate::(\{[^}]*)?\bhttp\b'

check() {
  local root="$1" found
  found="$(grep -rnE "$PATTERN" "$root/src/models" | awk -F: '{ print $1 ":" $2 }' || true)"
  if [[ -n "$found" ]]; then
    echo "model-layer: a model names the HTTP layer:" >&2
    printf '%s\n' "$found" | sed "s|^$root/|  |" >&2
    echo "move what the model needs into src/models/, or the mail that links into src/mail/." >&2
    return 1
  fi
  echo "model-layer: OK, no model names crate::http."
}

self_test() {
  local work
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  mkdir -p "$work/src/models"
  printf 'use laravel::http::client;\nuse crate::models::User;\n' >"$work/src/models/clean.rs"
  check "$work" >/dev/null || { echo "self-test: a clean tree failed" >&2; return 1; }
  for line in 'use crate::http::handlers::home;' 'use crate::{encryption, http::middleware::SignedIn};' \
    'let link = route!(crate::http::handlers::home::show)?;'; do
    printf '%s\n' "$line" >"$work/src/models/bad.rs"
    if check "$work" 2>/dev/null; then
      echo "self-test: missed: $line" >&2
      return 1
    fi
  done
  echo "model-layer: self-test OK."
}

case "${1:-}" in
  --self-test) self_test ;;
  *) check "${1:-$(git rev-parse --show-toplevel)}" ;;
esac
