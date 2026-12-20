#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Checks deploy/hetzner/bucket-policy.json: it parses, it denies every s3
# action on the backup bucket and its objects from any address but the
# server's, it names one IPv4 /32 and one IPv6 /64 as placeholders only (no
# real address in the repository), and it uses no NotAction, which Hetzner
# Object Storage does not support ("Supported actions"). It then fills the
# placeholders as deploy/hetzner/README.md step 13.4 does, with documentation
# addresses (RFC 5737, RFC 3849), and checks the result.
# No specification governs the rest: our own design.
#
# Usage: scripts/checks/bucket-policy.sh [file]
# Requires: jq.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
file="${1:-$root/deploy/hetzner/bucket-policy.json}"
failures=0
fail() {
  printf 'bucket-policy: %s\n' "$*" >&2
  failures=$((failures + 1))
}

# Prints the problems of the policy on stdin, given the two addresses it must name.
problems() {
  jq -r --arg v4 "$1" --arg v6 "$2" '
    def deny: .Statement[] | select(.Effect == "Deny");
    [
      (if [.. | objects | select(has("NotAction"))] | length > 0 then "uses NotAction" else empty end),
      (if [deny] | length != 1 then "holds \([deny] | length) Deny statements, not 1" else empty end),
      (deny | select(.Principal != "*") | "the Deny is not for every principal"),
      (deny | select(.Action != "s3:*") | "the Deny is not for every s3 action"),
      (deny | select((.Resource | sort) != ["arn:aws:s3:::opencash-backups", "arn:aws:s3:::opencash-backups/*"])
        | "the Deny does not cover the bucket and its objects"),
      (deny | select(.Condition != {"NotIpAddress": {"aws:SourceIp": [$v4, $v6]}})
        | "the Deny does not exempt exactly \($v4) and \($v6)"),
      (if [.Statement[] | select(.Effect == "Allow")] | length > 0 then "holds an Allow statement" else empty end)
    ] | .[]'
}

if ! jq -e . "$file" >/dev/null 2>&1; then
  fail "$file is not valid JSON"
else
  while IFS= read -r problem; do
    [[ -n $problem ]] && fail "$file: $problem"
  done < <(problems SERVER_IPV4_32 SERVER_IPV6_64 <"$file")
  filled="$(sed -e 's|SERVER_IPV4_32|203.0.113.10/32|' -e 's|SERVER_IPV6_64|2001:db8:1:2::/64|' "$file")"
  while IFS= read -r problem; do
    [[ -n $problem ]] && fail "$file, filled in: $problem"
  done < <(problems 203.0.113.10/32 2001:db8:1:2::/64 <<<"$filled")
fi

((failures == 0)) || exit 1
echo "bucket-policy: $file denies every s3 action outside the server's IPv4 /32 and IPv6 /64"
