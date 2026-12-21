#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Requires that each host negotiates the hybrid post-quantum group
# X25519MLKEM768 in a TLS 1.3 handshake with a verified certificate
# (docs/ARCHITECTURE.md 4.2). OpenSSL offers X25519MLKEM768 and X25519, as a
# browser does, so a server that lost the hybrid group falls back to X25519
# and fails here. OpenSSL 3.5 is the first release that knows the group. Each
# host gets three tries ten seconds apart, so one lost packet fails nothing.
# No specification governs the check itself: our own design.
#
# Usage: scripts/checks/production-tls.sh [--connect <address>] <host>...
#   --connect  dial this address, keeping the host as SNI and certificate name
set -euo pipefail

connect=""
if [[ ${1-} == --connect ]]; then
  connect="$2"
  shift 2
fi
if (($# == 0)); then
  echo "usage: scripts/checks/production-tls.sh [--connect <address>] <host>..." >&2
  exit 2
fi

version="$(openssl version)"
if [[ ! $version =~ ^OpenSSL\ ([0-9]+)\.([0-9]+) ]] ||
  ((BASH_REMATCH[1] < 3 || (BASH_REMATCH[1] == 3 && BASH_REMATCH[2] < 5))); then
  echo "production-tls: needs OpenSSL 3.5 or later, found: $version" >&2
  exit 2
fi

failures=0
for host in "$@"; do
  for try in 1 2 3; do
    out="$(timeout 20 openssl s_client -connect "${connect:-$host}:443" -servername "$host" \
      -verify_hostname "$host" -verify_return_error -tls1_3 -groups X25519MLKEM768:X25519 -brief \
      </dev/null 2>&1 || true)"
    grep -qx 'Negotiated TLS1.3 group: X25519MLKEM768' <<<"$out" && break
    [[ $try == 3 ]] || sleep 10
  done
  if grep -qx 'Negotiated TLS1.3 group: X25519MLKEM768' <<<"$out"; then
    echo "$host: TLS 1.3 with X25519MLKEM768"
  else
    got="$(grep -E '^(Negotiated TLS1.3 group|Peer Temp Key|Verification error):' <<<"$out" | head -1 || true)"
    echo "production-tls: $host did not negotiate X25519MLKEM768 (${got:-no handshake})" >&2
    failures=$((failures + 1))
  fi
done
((failures == 0))
