#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Serves OpenCash for the Playwright journeys (playwright.config.ts): the
# frontend build with the Fixtures pages (`--mode e2e`), with E2E_SSR=1 its SSR bundle, the APP_KEY, APP_URL and SITE_URL
# the journeys share (playwright.config.ts) or a fresh key, database sessions,
# the migrations as opencash_owner (a fresh schema outside CI), then the server on SERVER_PORT. DATABASE_URL names a
# throwaway database: in CI the job's, locally the one of
# `scripts/dev/with-scratch-services.sh <dir> -- npm run test:e2e`.
set -euo pipefail

: "${DATABASE_URL:?names the database of the journeys; run them under scripts/dev/with-scratch-services.sh}"
export APP_ENV=local APP_DEBUG=false SESSION_DRIVER=database
export APP_URL="${APP_URL:-http://app.opencash.localhost:${SERVER_PORT:-8000}}"
export SITE_URL="${SITE_URL:-http://opencash.localhost:${SERVER_PORT:-8000}}"
# The synthetic environment playwright.config.ts sets too, so a server started on its own matches.
while IFS='=' read -r key value; do
  if [[ "$key" =~ ^[A-Z_]+$ ]]; then
    export "$key=$value"
  fi
done < scripts/e2e/server.properties
export MAIL_LOGO_URL="${MAIL_LOGO_URL:-$APP_URL/mail/opencash-lockup.png}"

# A Sentry DSN on the app's own address, so the browser has the feedback form and sends nothing
# out; the tunnel keeps each page's envelopes on its own host, where the journeys answer them.
export VITE_SENTRY_DSN="${APP_URL/:\/\//://e2e@}/0" VITE_SENTRY_TUNNEL=/api/0/envelope/
npx vp build --mode e2e
# With E2E_SSR=1 the first page of a visit renders on the server, as in production (deploy/hetzner).
if [[ -n "${E2E_SSR:-}" ]]; then
  npx vp build --mode e2e --ssr
  export INERTIA_SSR=true
fi
APP_KEY="${APP_KEY:-$(cargo run --locked --quiet -- key:generate --show)}"
export APP_KEY
# Locally the scratch database is rebuilt, because an unreleased migration may have been edited in
# place since the last run; CI starts from an empty database of its own.
if [[ -n "${CI:-}" ]]; then
  cargo run --locked --quiet -- migrate --database migrations
else
  cargo run --locked --quiet -- migrate:fresh --database migrations
fi
# The journeys walk the signup, so the database opens it as the team does on the admin dashboard
# (#1159); the owner sets the row the dashboard's audit record sets.
owner_url="${DB_MIGRATIONS_URL:-${DATABASE_URL/opencash@/opencash_owner@}}"
psql "$owner_url" -q -v ON_ERROR_STOP=1 -c "UPDATE platform_settings SET signups_open = true"
# The framework reaches the SSR server on 127.0.0.1:13714 only, so a second run must not share it.
if [[ -n "${E2E_SSR:-}" ]] && (echo >/dev/tcp/127.0.0.1/13714) 2>/dev/null; then
  echo "$0: port 13714 is taken by another SSR server" >&2
  exit 1
fi
# The uploads are scanned (ARCHITECTURE 4.10); a stand-in answers for clamd and stops with the server.
CLAMD_SOCKET="/tmp/opencash-e2e-clamd-$$.sock"
export CLAMD_SOCKET
node scripts/e2e/fake-clamd.mjs "$CLAMD_SOCKET" &
clamd=$!
pids=("$clamd")
if [[ -n "${E2E_SSR:-}" ]]; then
  node bootstrap/ssr/app.js &
  pids+=("$!")
fi
trap 'kill "${pids[@]}"; rm -f "$CLAMD_SOCKET"' EXIT
cargo run --locked --quiet
