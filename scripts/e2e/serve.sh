#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# Serves OpenCash for the Playwright journeys (playwright.config.ts): the
# frontend build with the Fixtures pages (`--mode e2e`), a fresh APP_KEY, the
# migrations, then the server on SERVER_PORT. DATABASE_URL names a throwaway
# database.
set -euo pipefail

: "${DATABASE_URL:?DATABASE_URL names the database of the journeys}"
export APP_ENV=local APP_DEBUG=false

npx vp build --mode e2e
APP_KEY="$(cargo run --locked --quiet -- key:generate --show)"
export APP_KEY
cargo run --locked --quiet -- migrate
exec cargo run --locked --quiet
