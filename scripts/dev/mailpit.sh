#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Starts Mailpit, the local mail catcher, so every e-mail the app sends shows
# in Mailpit's web UI as it renders:
#
#   scripts/dev/mailpit.sh <dir>                     # start it and wait for Ctrl-C
#   scripts/dev/mailpit.sh <dir> -- cargo run -- serve
#
# Mailpit listens on free ports on 127.0.0.1 and requires STARTTLS
# (--smtp-require-starttls) with a localhost certificate of a development CA
# from scripts/dev/postgres-tls.sh, because OpenCash's smtp transport upgrades
# before any mail and checks the certificate (src/mail.rs). Mailpit docs,
# "SMTP with STARTTLS" and "Runtime options" (docs/VERSIONS.md pins the
# version). The script prints the web UI address and the variables that send
# the app's mail there, exports them for the command, and stops Mailpit by PID
# when the command ends or on Ctrl-C. The default mailer stays `log`.
# It needs mailpit (Homebrew: brew install mailpit), openssl and node.
set -euo pipefail

if [[ $# -lt 1 || ($# -gt 1 && $2 != "--") || $# -eq 2 ]]; then
  echo "usage: $0 <dir> [-- <command> [args...]]" >&2
  exit 2
fi
root="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$1"
run="$(mktemp -d "$(cd "$1" && pwd)/mailpit.XXXXXX")"
shift
[[ $# -eq 0 ]] || shift

for tool in mailpit openssl node; do
  command -v "$tool" >/dev/null || {
    echo "$0: $tool is not on the PATH" >&2
    exit 1
  }
done

free_port() {
  node -e 'const s = require("net").createServer().listen(0, "127.0.0.1", () => { console.log(s.address().port); s.close(); });'
}

mailpit_pid=""
stop() {
  local status=$?
  set +e
  if [[ -n $mailpit_pid ]]; then
    kill "$mailpit_pid" 2>/dev/null
    wait "$mailpit_pid" 2>/dev/null
  fi
  rm -r "$run"
  exit "$status"
}
trap stop EXIT
trap 'exit 130' INT TERM

"$root/scripts/dev/postgres-tls.sh" "$run/tls" >/dev/null
smtp_port="$(free_port)"
web_port="$(free_port)"
mailpit --listen "127.0.0.1:$web_port" --smtp "127.0.0.1:$smtp_port" \
  --smtp-tls-cert "$run/tls/server.crt" --smtp-tls-key "$run/tls/server.key" --smtp-require-starttls \
  >"$run/mailpit.log" 2>&1 &
mailpit_pid=$!
for _ in $(seq 60); do
  kill -0 "$mailpit_pid" 2>/dev/null || break
  node -e "require('net').connect($smtp_port, '127.0.0.1').on('connect', () => process.exit(0)).on('error', () => process.exit(1))" &&
    break
  sleep 0.5
done
kill -0 "$mailpit_pid" 2>/dev/null || {
  echo "$0: Mailpit did not start:" >&2
  tail -n 20 "$run/mailpit.log" >&2
  exit 1
}

export MAIL_MAILER=smtp MAIL_HOST=localhost MAIL_PORT="$smtp_port" MAIL_CA_FILE="$run/tls/ca.crt"
echo "Mailpit: http://127.0.0.1:$web_port"
echo "MAIL_MAILER=smtp MAIL_HOST=localhost MAIL_PORT=$smtp_port MAIL_CA_FILE=$run/tls/ca.crt"
if [[ $# -gt 0 ]]; then
  "$@"
else
  echo "Ctrl-C stops Mailpit."
  wait "$mailpit_pid"
fi
