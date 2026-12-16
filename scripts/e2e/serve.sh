#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# Serves OpenCash for the Playwright journeys (playwright.config.ts): the
# frontend build with the Fixtures pages (`--mode e2e`), the APP_KEY and APP_URL
# the journeys share (playwright.config.ts) or a fresh key, database sessions,
# the migrations, then the server on SERVER_PORT. DATABASE_URL names a
# throwaway database.
set -euo pipefail

: "${DATABASE_URL:?DATABASE_URL names the database of the journeys}"
export APP_ENV=local APP_DEBUG=false SESSION_DRIVER=database
export APP_URL="${APP_URL:-http://localhost:${SERVER_PORT:-8000}}"

npx vp build --mode e2e
APP_KEY="${APP_KEY:-$(cargo run --locked --quiet -- key:generate --show)}"
export APP_KEY
cargo run --locked --quiet -- migrate
exec cargo run --locked --quiet
