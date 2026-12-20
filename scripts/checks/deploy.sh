#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Runs opencash-deploy from deploy/hetzner/root/ on synthetic releases in a
# temporary folder. Stubs stand in for curl (the release downloads, and
# /api/version answered by the release `current` points at), gh, systemd-run,
# systemctl, runuser, psql (the tables that hold rows) and sleep. Each
# release's `opencash` keeps its migrations in a file that stands for the
# database and prints `migrate:status` as laravel-rust 0.4 does
# (migrations.md, "Checking which migrations have run"); tests/it/database.rs
# pins that line on the real binary. Cases: a first deploy, a newer one with a
# migration, going back past that migration with data (refused, nothing
# changes), going back to a release with the same migrations, a release that
# does not answer (the previous one runs again), a sha256 mismatch, an edited
# migration with data (refused) and on an empty database (rebuilt), going back
# past a migration on an empty database (rebuilt), and a server without a
# record of its schema that holds data (refused). No specification governs
# the rest: our own design.
#
# Usage: scripts/checks/deploy.sh
# Requires: GNU coreutils, findutils and util-linux (flock), as on the server;
# on macOS from Homebrew (brew install coreutils findutils util-linux).
set -euo pipefail

for gnu in {/opt/homebrew,/usr/local}/opt/{coreutils,findutils}/libexec/gnubin {/opt/homebrew,/usr/local}/opt/util-linux/bin; do
  [[ -d $gnu ]] && PATH="$gnu:$PATH"
done
if ! mv --version >/dev/null 2>&1 || ! find / -maxdepth 0 -printf "" >/dev/null 2>&1 || ! command -v flock >/dev/null; then
  echo "deploy: needs GNU coreutils, findutils and util-linux (flock), as on the server; on macOS: brew install coreutils findutils util-linux" >&2
  exit 1
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
deploy="$root/deploy/hetzner/root/usr/local/sbin/opencash-deploy"
target=aarch64-unknown-linux-gnu
failures=0
fail() {
  printf 'deploy: %s\n' "$*" >&2
  failures=$((failures + 1))
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
export DEPLOY_ROOT="$tmp/opt" DEPLOY_LOCK="$tmp/deploy.lock" DATABASE="$tmp/database" \
  DOWNLOADS="$tmp/downloads" UNITS="$tmp/units" ROWS="$tmp/rows" REBUILDS="$tmp/rebuilds" PATH="$tmp/bin:$PATH"
mkdir -p "$DEPLOY_ROOT/releases" "$tmp/bin" "$DOWNLOADS"
touch "$DATABASE" "$UNITS" "$ROWS" "$REBUILDS"

cat >"$tmp/bin/curl" <<'STUB'
#!/usr/bin/env bash
out=
while (($#)); do
  case $1 in
    -o) out=$2; shift 2 ;;
    -H | --proto | --retry | --max-time) shift 2 ;;
    -*) shift ;;
    *) url=$1; shift ;;
  esac
done
case $url in
  http://127.0.0.1:8000/api/version) [[ -s $DEPLOY_ROOT/current/answers ]] && cat "$DEPLOY_ROOT/current/answers" ;;
  https://github.com/OpenHospi/OpenCash/releases/download/*) cp "$DOWNLOADS/${url##*/download/}" "$out" 2>/dev/null ;;
  *) exit 2 ;;
esac
STUB
cat >"$tmp/bin/systemd-run" <<'STUB'
#!/usr/bin/env bash
while [[ $1 == -* ]]; do
  if [[ $1 == -p ]]; then shift 2; else shift; fi
done
exec "$@"
STUB
cat >"$tmp/bin/systemctl" <<'STUB'
#!/usr/bin/env bash
echo "$*" >>"$UNITS"
STUB
cat >"$tmp/bin/runuser" <<'STUB'
#!/usr/bin/env bash
while [[ $1 != -- ]]; do shift; done
shift
exec "$@"
STUB
cat >"$tmp/bin/psql" <<'STUB'
#!/usr/bin/env bash
cat >/dev/null
paste -sd' ' "$ROWS"
STUB
printf '#!/usr/bin/env bash\n' >"$tmp/bin/gh"
printf '#!/usr/bin/env bash\n' >"$tmp/bin/sleep"
chmod +x "$tmp/bin/"*

# Publishes release <version> holding <migration[:source]...>; SILENT=1 makes one that never
# answers.
release() {
  local version="$1" name="opencash-$1-$target" migration names=()
  shift
  mkdir -p "$tmp/build/$name" "$DOWNLOADS/v$version"
  for migration; do
    names+=("${migration%%:*}")
    printf '%s  database/migrations/%s.rs\n' "$(printf '%s' "${migration#*:}" | sha256sum | cut -d' ' -f1)" \
      "${migration%%:*}"
  done >"$tmp/build/$name/migrations.sha256"
  local answers="{\"version\":\"$version\"}"
  [[ ${SILENT:-} ]] && answers=
  printf '%s' "$answers" >"$tmp/build/$name/answers"
  {
    printf '#!/usr/bin/env bash\nset -euo pipefail\nmine=(%s)\n' "${names[*]}"
    cat <<'BINARY'
has() { grep -qxF "$1" "$DATABASE"; }
case "$*" in
  "migrate:status --database migrations")
    echo "Migration                         Batch  Status"
    for m in "${mine[@]}"; do
      if has "$m"; then echo "$m  1      ran"; else echo "$m         pending"; fi
    done
    while read -r m; do
      [[ " ${mine[*]} " == *" $m "* ]] || echo "$m  1      ran, not registered"
    done <"$DATABASE"
    ;;
  "migrate --force --database migrations")
    for m in "${mine[@]}"; do has "$m" || echo "$m" >>"$DATABASE"; done
    ;;
  "migrate:fresh --force --database migrations")
    printf '%s\n' "${mine[@]}" >"$DATABASE"
    echo rebuilt >>"$REBUILDS"
    ;;
  *) exit 64 ;;
esac
BINARY
  } >"$tmp/build/$name/opencash"
  chmod +x "$tmp/build/$name/opencash"
  tar -czf "$DOWNLOADS/v$version/$name.tar.gz" -C "$tmp/build" "$name"
  (cd "$DOWNLOADS/v$version" && sha256sum "$name.tar.gz" >SHA256SUMS)
}

# Deploys <version> and checks the exit status, the release `current` names,
# the database's migrations and, on a refusal, the reason.
expect() {
  local name="$1" version="$2" status="$3" current="$4" migrations="$5" reason="${6:-}" output got
  set +e
  output="$(SSH_ORIGINAL_COMMAND="deploy v$version" "$deploy" 2>&1 <<<$'deploy\nsynthetic-token')"
  got=$?
  set -e
  [[ $got == "$status" ]] || fail "$name: exit $got, expected $status: $output"
  [[ $(readlink "$DEPLOY_ROOT/current") == "releases/$current" ]] ||
    fail "$name: current is $(readlink "$DEPLOY_ROOT/current"), expected releases/$current"
  [[ $(paste -sd' ' "$DATABASE") == "$migrations" ]] ||
    fail "$name: the database holds '$(paste -sd' ' "$DATABASE")', expected '$migrations'"
  [[ -z $reason || $output == *"$reason"* ]] || fail "$name: no '$reason' in: $output"
}

release 0.1.0 m1
release 0.2.0 m1 m2
release 0.2.1 m1 m2
SILENT=1 release 0.2.2 m1 m2
release 0.2.3 m1 m2
release 0.3.0 m1 m2:edited
sums="$DOWNLOADS/v0.2.3/SHA256SUMS"
sed 's/^[0-9a-f]\{64\}/'"$(printf '0%.0s' {1..64})"'/' "$sums" >"$sums.new" && mv "$sums.new" "$sums"
rebuilds() { [[ $(wc -l <"$REBUILDS") == "$2" ]] || fail "$1: $(wc -l <"$REBUILDS") rebuilds, expected $2"; }

expect "a first deploy" 0.1.0 0 0.1.0 "m1"
rebuilds "a first deploy" 1
expect "a newer release with a migration" 0.2.0 0 0.2.0 "m1 m2"
rebuilds "a newer release with a migration" 1
echo users >"$ROWS"
restarts="$(wc -l <"$UNITS")"
expect "back past a migration with data" 0.1.0 1 0.2.0 "m1 m2" \
  "the database ran migrations v0.1.0 does not have: m2; going back past a migration means restoring a backup"
[[ $(wc -l <"$UNITS") == "$restarts" ]] || fail "back past a migration with data: a unit stopped or restarted"
expect "a release with the same migrations" 0.2.1 0 0.2.1 "m1 m2"
expect "back to a release with the same migrations" 0.2.0 0 0.2.0 "m1 m2"
expect "a release that does not answer" 0.2.2 1 0.2.0 "m1 m2" "v0.2.2 did not answer on 127.0.0.1:8000; releases/0.2.0 runs again"
expect "a sha256 mismatch" 0.2.3 1 0.2.0 "m1 m2" "does not match SHA256SUMS"
printf '%s\n' verenigingen journal_entries >"$ROWS"
restarts="$(wc -l <"$UNITS")"
expect "an edited migration with data" 0.3.0 1 0.2.0 "m1 m2" \
  "v0.3.0 changes migrations the database ran (database/migrations/m2.rs) and verenigingen journal_entries hold rows"
[[ $(wc -l <"$UNITS") == "$restarts" ]] || fail "an edited migration with data: a unit stopped or restarted"
rebuilds "an edited migration with data" 1
: >"$ROWS"
expect "an edited migration on an empty database" 0.3.0 0 0.3.0 "m1 m2"
rebuilds "an edited migration on an empty database" 2
grep -qx "stop opencash-ssr.service opencash-web.service opencash-queue.service opencash-congressus.service" "$UNITS" ||
  fail "an edited migration on an empty database: the units did not stop for the rebuild"
expect "back past a migration on an empty database" 0.1.0 0 0.1.0 "m1"
rebuilds "back past a migration on an empty database" 3
rm "$DEPLOY_ROOT/schema.sha256"
echo signups >"$ROWS"
expect "no record of the schema with data" 0.2.1 1 0.1.0 "m1" "(no record of the schema's migrations) and signups hold rows"
rebuilds "no record of the schema with data" 3
kept="$(find "$DEPLOY_ROOT/releases" -mindepth 1 -maxdepth 1 -type d ! -name '.*' | wc -l)"
((kept <= 4)) || fail "$kept releases kept, expected the running one, two others and at most one refused"

((failures == 0)) || exit 1
echo "deploy: every case passes"
