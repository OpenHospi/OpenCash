#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
#
# Claude Code PreToolUse hook (matcher: Edit|Write).
# Blocks a hand edit of a file a tool or an upstream owns:
#   - Cargo.lock and package-lock.json (cargo and npm write them)
#   - docs/specs/** except docs/specs/README.md (vendored verbatim by
#     scripts/vendor/, .claude/rules/vendored-inputs.md)
#   - database/schema/*.sql (`laravel schema:dump` writes it)
#   - .agents/skills/** and the symlinks to it under .claude/skills/ (the
#     framework skills the Laravel for Rust scaffold ships)
#   - public/build/** and bootstrap/ssr/** (Vite Plus build output)
#   - an existing file whose first lines carry an `@generated` marker (the
#     rules-as-code output: change the source data or the generator)
#
# Exit 2 blocks; exit 0 allows.

set -euo pipefail
# shellcheck source-path=SCRIPTDIR source=lib.sh
source "$(dirname "$0")/lib.sh"

read_payload || exit 0
file="$(field '.tool_input.file_path')"
[[ -n "$file" ]] || exit 0

root="$(checkout_root "$file")"
rel="${file#"$root"/}"

block() {
  echo "BLOCKED: $rel $1" >&2
  exit 2
}

case "$rel" in
Cargo.lock) block "is written by cargo. Change Cargo.toml with 'cargo add <crate>@<version>' or run 'cargo update -p <crate>'." ;;
package-lock.json) block "is written by npm. Change dependencies with 'npm install <pkg>@<exact-version>' or run 'npm install'." ;;
docs/specs/README.md) ;;
docs/specs/*) block "is a vendored source and stays verbatim. Change its pin in docs/VERSIONS.md and rerun its script under scripts/vendor/ (.claude/rules/vendored-inputs.md)." ;;
database/schema/*.sql) block "is a schema dump written by 'laravel schema:dump'. Change the schema with a new migration (/db-migration)." ;;
.agents/skills/* | .claude/skills/writing-laravel-rust-apps/* | .claude/skills/database-and-models/* | .claude/skills/validation-and-input/* | .claude/skills/auth-and-authorization/* | .claude/skills/queues-and-workflows/* | .claude/skills/testing-laravel-rust-apps/* | .claude/skills/inertia-frontend/* | .claude/skills/upgrading-laravel-rust/*)
  block "is a framework skill shipped with the Laravel for Rust scaffold. Record a disagreement as an upstream report; write project guidance in .claude/rules/laravel-rust.md or a project skill of its own." ;;
public/build/* | bootstrap/ssr/*) block "is Vite Plus build output. Change the source under resources/ and run 'npm run build'." ;;
*) ;;
esac

if [[ -f "$file" ]] && head -n 5 "$file" 2>/dev/null | grep '@generated' >/dev/null; then
  block "carries an @generated marker. Change the source data or the generator and regenerate; never the output."
fi

exit 0
