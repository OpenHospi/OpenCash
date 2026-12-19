#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Runs opencash-bao-watch from deploy/hetzner/root/ on synthetic OpenBao audit
# lines: the app's and the backup's own requests pass; a refusal, a deleted
# key, a root or unknown token, generate-root and any other sys/ path fail the
# run; a new vereniging key or sign-in-lookup key, and nothing else, leaves the
# marker that starts a backup.
# It also checks that a second run reports nothing new, that a line written
# later is read once, that a half-written line waits for its newline, and
# that after a rotation the rest of the old log and the new log are both
# read. The lines have
# the shape of OpenBao 2.7.3's file audit device (each line a JSON object
# whose `type` is `request` or `response`; OpenBao docs, "Audit Devices",
# "Format"), cut to the fields the watch reads.
# No specification governs the rest: our own design.
#
# Usage: scripts/checks/openbao-watch.sh
# Requires: jq.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
failures=0
fail() {
  printf 'openbao-watch: %s\n' "$*" >&2
  failures=$((failures + 1))
}

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
watch="$root/deploy/hetzner/root/usr/local/sbin/opencash-bao-watch"
export AUDIT_LOG="$tmp/audit.log" STATE_FILE="$tmp/seen" NEW_KEY_FILE="$tmp/new-key"

# Prints one audit line: type, token policies (a JSON array, or null for a
# request without a token), operation, path and error.
line() {
  jq -cn --arg type "$1" --argjson policies "$2" --arg operation "$3" --arg path "$4" --arg error "${5:-}" '
    {time: "2026-12-17T12:00:00Z", type: $type,
     auth: (if $policies == null then {token_type: "default"}
            else {client_token: "hmac-sha256:synthetic", accessor: "hmac-sha256:synthetic",
                  display_name: "token", policies: $policies, token_policies: $policies,
                  token_type: "service"} end),
     request: {id: "synthetic", operation: $operation, path: $path}}
    + (if $error == "" then {} else {error: $error} end)'
}
# Writes both the request and the response line of one request.
both() {
  line request "$@"
  line response "$@"
}

# Runs the watch; checks its exit status and that its report holds each
# expected reason and path, and nothing else.
expect() {
  local name="$1" status="$2" report got
  shift 2
  set +e
  report="$("$watch" 2>&1)"
  got=$?
  set -e
  [[ $got == "$status" ]] || fail "$name: exit $got, expected $status; reported: $report"
  for want in "$@"; do
    grep -qxF -- "$want" <<<"$report" || fail "$name: no line '$want' in: $report"
  done
  [[ $(grep -c . <<<"$report") == "$#" ]] || fail "$name: reported $(grep -c . <<<"$report") lines, expected $#: $report"
}

app='["opencash-app"]'
backup='["opencash-backup"]'
deletion='["opencash-key-delete"]'
denied=$'1 error occurred:\n\t* permission denied\n\n'

{
  both "$app" update transit/keys/vereniging-7
  both "$app" update transit/datakey/wrapped/vereniging-7
  both "$app" update transit/decrypt/vereniging-7
  both "$app" update transit/rewrap/vereniging-7
  both "$app" update auth/token/renew-self
  both "$app" update transit/decrypt/vereniging-7 $'1 error occurred:\n\t* invalid request\n\n'
  both "$backup" update auth/token/renew-self
  both "$backup" read sys/storage/raft/snapshot
} >"$AUDIT_LOG"
expect "the app and the backup" 0
[[ -f $NEW_KEY_FILE ]] || fail "a new vereniging key left no marker"
rm -f "$NEW_KEY_FILE"

both "$app" update transit/keys/sign-in-lookup >>"$AUDIT_LOG"
both "$deletion" update auth/token/renew-self >>"$AUDIT_LOG"
expect "the sign-in-lookup key and the deletion token's renewal" 0
[[ -f $NEW_KEY_FILE ]] || fail "a new sign-in-lookup key left no marker"
rm -f "$NEW_KEY_FILE"

{
  both "$app" read transit/keys/vereniging-7 "$denied"
  both null update transit/decrypt/vereniging-7 "$denied"
  both '["root"]' list transit/keys/
  both '["root"]' update sys/generate-root-token/attempt
  both null update sys/generate-root/attempt
  both "$deletion" update transit/keys/vereniging-7/config
  both "$deletion" delete transit/keys/vereniging-7
  both "$app" update sys/mounts/transit
  both "$backup" read sys/raw/core
} >>"$AUDIT_LOG"
expect "unusual use" 1 \
  "refused: transit/keys/vereniging-7 [opencash-app]" \
  "refused, unknown token: transit/decrypt/vereniging-7 []" \
  "unknown token: transit/keys/ [root]" \
  "unknown token, sys/ path: sys/generate-root-token/attempt [root]" \
  "unknown token, sys/ path: sys/generate-root/attempt []" \
  "key deleted: transit/keys/vereniging-7 [opencash-key-delete]" \
  "sys/ path: sys/mounts/transit [opencash-app]" \
  "sys/ path: sys/raw/core [opencash-backup]"
[[ ! -f $NEW_KEY_FILE ]] || fail "a deleted or read key left the marker"
expect "a second run" 0

both "$app" update transit/decrypt/vereniging-7 >>"$AUDIT_LOG"
expect "the app's later request" 0
both "$app" update transit/keys/vereniging-8 "$denied" >>"$AUDIT_LOG"
expect "a refused key" 1 "refused: transit/keys/vereniging-8 [opencash-app]"
[[ ! -f $NEW_KEY_FILE ]] || fail "a refused key left the marker"

line request '["root"]' update auth/token/create >>"$AUDIT_LOG"
line response '["root"]' update auth/token/create | tr -d '\n' >>"$AUDIT_LOG"
expect "a half-written line" 0
printf '\n' >>"$AUDIT_LOG"
expect "the line once written" 1 "unknown token: auth/token/create [root]"

both "$app" update transit/keys/vereniging-9 >>"$AUDIT_LOG"
mv "$AUDIT_LOG" "$tmp/audit.log.1"
both '["root"]' read sys/policies/acl/opencash-app >"$AUDIT_LOG"
expect "a rotated log" 1 "unknown token, sys/ path: sys/policies/acl/opencash-app [root]"
[[ -f $NEW_KEY_FILE ]] || fail "a key written to the log just before its rotation left no marker"
rm -f "$NEW_KEY_FILE"
expect "after the rotation" 0

printf 'not json\n' >>"$AUDIT_LOG"
# jq's own parse error goes to the journal too, so this case checks only the watch's line.
if report="$("$watch" 2>&1)"; then
  fail "a line that is not JSON: the run passed"
elif ! grep -qxF "$AUDIT_LOG: a line is not JSON" <<<"$report"; then
  fail "a line that is not JSON: reported $report"
fi
expect "after the line that is not JSON" 0

rm "$AUDIT_LOG"
expect "no log yet" 0

((failures == 0)) || exit 1
echo "openbao-watch: every case passes"
