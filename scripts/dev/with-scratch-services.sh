#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Runs a command against a fresh PostgreSQL and a dev-mode OpenBao of its own,
# as CI does (.github/actions/postgres-tls, .github/actions/openbao), so a
# worktree runs the gate without the main checkout's environment file:
#
#   scripts/dev/with-scratch-services.sh <dir> -- cargo test
#   scripts/dev/with-scratch-services.sh <dir> -- npm run test:e2e
#   scripts/dev/with-scratch-services.sh <dir> -- laravel make:migration <name>
#
# Both services listen on free ports on 127.0.0.1 and keep their data in a
# new folder under <dir>. PostgreSQL takes TLS 1.3 only, with the certificate
# of scripts/dev/postgres-tls.sh, and DATABASE_URL verifies it
# (sslmode=verify-full). The script exports DATABASE_URL, OPENBAO_ADDR,
# OPENBAO_TOKEN, OPENBAO_ADMIN_TOKEN, OPENBAO_THROWAWAY_ADDR (cargo test refuses any other
# OpenBao, src/testing.rs), SESSION_DRIVER, APP_ENV (local unless set), a free
# E2E_PORT for the journeys' server, RUST_TEST_THREADS and a TMPDIR of its
# own, runs the command, then stops both services by PID and
# removes the folder. It needs initdb, pg_ctl and psql (PostgreSQL 18), bao
# (OpenBao, docs/VERSIONS.md), openssl and node on the PATH. On macOS, Homebrew's openbao formula links
# bao; postgresql@18 is keg-only, so add "$(brew --prefix postgresql@18)/bin"
# to the PATH yourself.
set -euo pipefail

if [[ $# -lt 3 || $2 != "--" ]]; then
  echo "usage: $0 <dir> -- <command> [args...]" >&2
  exit 2
fi
root="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$1"
run="$(mktemp -d "$(cd "$1" && pwd)/services.XXXXXX")"
shift 2

for tool in initdb pg_ctl psql bao openssl node; do
  command -v "$tool" >/dev/null || {
    echo "$0: $tool is not on the PATH" >&2
    exit 1
  }
done

# A migration can pass on one minor of PostgreSQL and fail on another, so the scratch server runs the
# version CI runs, as docs/VERSIONS.md pins it.
pinned="$(sed -n 's/^| PostgreSQL (tests and CI) | \([0-9][0-9.]*\) .*/\1/p' "$root/docs/VERSIONS.md")"
running="$("$(dirname "$(command -v pg_ctl)")/postgres" --version | sed -n 's/.* \([0-9][0-9]*\.[0-9][0-9]*\).*/\1/p')"
if [[ -z $pinned || $running != "$pinned" ]]; then
  echo "$0: PostgreSQL ${running:-of unknown version} is on the PATH; CI runs ${pinned:-a version docs/VERSIONS.md does not name} (docs/VERSIONS.md)" >&2
  exit 1
fi

free_port() {
  node -e 'const s = require("net").createServer().listen(0, "127.0.0.1", () => { console.log(s.address().port); s.close(); });'
}

bao_pid=""
stop() {
  local status=$?
  set +e
  if [[ -n $bao_pid ]]; then
    kill "$bao_pid" 2>/dev/null
    wait "$bao_pid" 2>/dev/null
  fi
  # The data goes with the folder, so an immediate shutdown skips the shutdown checkpoint, which
  # takes minutes on a loaded machine; a server that still runs is killed before its folder goes.
  if [[ -f $run/pgdata/postmaster.pid ]]; then
    pg_ctl -D "$run/pgdata" -m immediate -t 60 stop >/dev/null ||
      kill -KILL "$(head -n 1 "$run/pgdata/postmaster.pid")" 2>/dev/null
  fi
  rm -rf "$run"
  exit "$status"
}
trap stop EXIT
trap 'exit 130' INT TERM

"$root/scripts/dev/postgres-tls.sh" "$run/tls" >/dev/null
initdb -D "$run/pgdata" -U postgres --auth=trust --encoding=UTF8 --locale=C >"$run/initdb.log"
echo "include '$run/tls/tls.conf'" >>"$run/pgdata/postgresql.conf"
# The server is thrown away after the run, so it skips durability and vacuum: on a loaded machine a
# test run's CREATE DATABASE waited on disk flushes, and an autovacuum worker queued behind it on
# template1 held up the next one for up to 15 seconds.
printf '%s\n' "fsync = off" "synchronous_commit = off" "full_page_writes = off" "autovacuum = off" \
  >>"$run/pgdata/postgresql.conf"
# free_port closes the port it found before a server binds it, so another run can take it in
# between; a server that cannot bind its port is started again on a new one. Every scratch server
# listens on 127.0.0.1 only, where free_port looks: on localhost PostgreSQL would also take ::1,
# where the browser of another run's journeys tries its server first and read PostgreSQL's answer
# as net::ERR_INVALID_HTTP_RESPONSE.
for attempt in 1 2 3 4 5; do
  pg_port="$(free_port)"
  : >"$run/postgres.log"
  pg_ctl -D "$run/pgdata" -o "-p $pg_port -k '' -c listen_addresses=127.0.0.1" -l "$run/postgres.log" -w start >/dev/null && break
  grep -q "Address already in use" "$run/postgres.log" && [[ $attempt -lt 5 ]] || {
    echo "$0: PostgreSQL did not start:" >&2
    tail -n 20 "$run/postgres.log" >&2
    exit 1
  }
done
admin="host=127.0.0.1 port=$pg_port user=postgres dbname=postgres sslmode=verify-full sslrootcert=$run/tls/ca.crt"
psql "$admin" -q -v ON_ERROR_STOP=1 -f "$root/database/roles.sql" -c "ALTER ROLE opencash_owner CREATEDB" -c "CREATE DATABASE opencash OWNER opencash_owner"

token="$(openssl rand -hex 24)"
export BAO_TOKEN="$token"
for attempt in 1 2 3 4 5; do
  bao_port="$(free_port)"
  # A dev server writes its token to ~/.vault-token, so two runs that start at once fail on the
  # same file; each server gets the run's folder as its home.
  HOME="$run" bao server -dev -dev-root-token-id="$token" -dev-listen-address="127.0.0.1:$bao_port" >"$run/openbao.log" 2>&1 &
  bao_pid=$!
  export BAO_ADDR="http://127.0.0.1:$bao_port"
  # A loaded machine can take well over 30 seconds to start a dev server, so wait up to two minutes
  # for it to serve its mounts. Only our own server counts: another run's OpenBao on a port taken
  # in between refuses our token.
  up=""
  for _ in $(seq 240); do
    if ! kill -0 "$bao_pid" 2>/dev/null || grep -q "address already in use" "$run/openbao.log"; then
      break
    fi
    bao secrets list >/dev/null 2>&1 && up=1 && break
    sleep 0.5
  done
  [[ -n $up ]] && bao secrets enable transit >/dev/null &&
    bao secrets enable -path=audit-anchors -version=1 kv >/dev/null && break
  kill "$bao_pid" 2>/dev/null || true
  wait "$bao_pid" 2>/dev/null || true
  bao_pid=""
  grep -q "address already in use" "$run/openbao.log" && [[ $attempt -lt 5 ]] || {
    echo "$0: OpenBao did not start:" >&2
    tail -n 20 "$run/openbao.log" >&2
    exit 1
  }
done
# Admin requests use a token of the server's own admin policy, as on the server (opencash-bao-init).
bao policy write opencash-admin "$root/deploy/hetzner/openbao/root/etc/opencash/openbao/opencash-admin.hcl" >/dev/null
admin_token="$(bao token create -policy=opencash-admin -no-default-policy -orphan -period=768h -field=token)"
unset BAO_ADDR BAO_TOKEN

export DATABASE_URL="postgres://opencash@127.0.0.1:$pg_port/opencash?sslmode=verify-full&sslrootcert=$run/tls/ca.crt"
export OPENBAO_ADDR="http://127.0.0.1:$bao_port" OPENBAO_TOKEN="$token" OPENBAO_ADMIN_TOKEN="$admin_token"
# The tests run only against an OpenBao named as thrown away after the run (src/testing.rs).
export OPENBAO_THROWAWAY_ADDR="$OPENBAO_ADDR"
# The app refuses to boot without a session driver, and outside APP_ENV=local or testing without
# DB_REKEY_URL (src/config/database.rs), so `laravel make:migration` needs both too.
export SESSION_DRIVER="${SESSION_DRIVER:-database}"
export APP_ENV="${APP_ENV:-local}"
# Each test thread builds its own database copy when the run starts, and a test's pool must connect
# within the framework's fixed 5 seconds (laravel-rust-database 0.4.0 `TEST_ACQUIRE_TIMEOUT`). With
# three runs starting at once on one machine, 8 threads each missed it and 6 did not; with a
# pool of 4 each (src/testing.rs) they stay well under PostgreSQL's max_connections of 100.
export RUST_TEST_THREADS="${RUST_TEST_THREADS:-6}"
# laravel-rust-database 0.4.0 locks a test's database copy with a file in the temporary directory
# named after the database name alone (src/db/migrations/refresh.rs, `Slot::lease`), so parallel
# runs against their own servers would share one numbering, and a run would build a copy for every
# number another run holds.
mkdir "$run/tmp"
export TMPDIR="$run/tmp"
# The port of the server the browser journeys start (playwright.config.ts), below every system's
# ephemeral range (Linux 32768, macOS 49152). The server listens on 127.0.0.1 alone, and Chromium
# tries ::1 first for a .localhost host: on an ephemeral port the kernel may hand that same port to
# Chromium's own ::1 connection, which then reads back its own request (ERR_INVALID_HTTP_RESPONSE).
E2E_PORT="$(node -e '
  const net = require("net");
  const free = (port, host) => new Promise((ok) => {
    const s = net.createServer().once("error", () => ok(false)).listen(port, host, () => s.close(() => ok(true)));
  });
  (async () => {
    for (;;) {
      const port = 10000 + Math.floor(Math.random() * 22000);
      if ((await free(port, "127.0.0.1")) && (await free(port, "::1"))) return console.log(port);
    }
  })();
')"
export E2E_PORT
"$@"
