#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Starts the test OpenBao in dev mode (OpenBao documentation, "Dev server
# mode") with the Transit engine at transit/ and the KV engine of the audit
# anchors at audit-anchors/, as the app expects. The root
# token is random per job and lives only in this job's environment.
#
# Usage: VERSION=<x.y.z> SHA256=<of the linux_amd64 tarball> start.sh
# Writes OPENBAO_ADDR, OPENBAO_TOKEN, OPENBAO_ADMIN_TOKEN and OPENBAO_THROWAWAY_ADDR to $GITHUB_ENV.
set -euo pipefail

: "${VERSION:?VERSION names the OpenBao release}"
: "${SHA256:?SHA256 is the checksum of the release tarball}"
dir="${RUNNER_TEMP:?}/openbao"
mkdir -p "$dir"
cd "$dir"

tarball="openbao_${VERSION}_linux_amd64.tar.gz"
curl -fsSL -o "$tarball" "https://github.com/openbao/openbao/releases/download/v${VERSION}/${tarball}"
echo "${SHA256}  ${tarball}" | sha256sum -c -
tar -xzf "$tarball" bao

token="$(openssl rand -hex 24)"
echo "::add-mask::$token"
nohup ./bao server -dev -dev-root-token-id="$token" -dev-listen-address=127.0.0.1:8200 >bao.log 2>&1 &
export BAO_ADDR=http://127.0.0.1:8200 BAO_TOKEN="$token"
timeout 60 bash -c 'until ./bao status >/dev/null 2>&1; do sleep 1; done'
./bao secrets enable transit
./bao secrets enable -path=audit-anchors -version=1 kv
# Admin requests use a token of the server's own admin policy, as on the server (opencash-bao-init).
./bao policy write opencash-admin "${GITHUB_WORKSPACE:?}/deploy/hetzner/openbao/root/etc/opencash/openbao/opencash-admin.hcl"
admin_token="$(./bao token create -policy=opencash-admin -no-default-policy -orphan -period=768h -field=token)"
echo "::add-mask::$admin_token"

{
  echo "OPENBAO_ADDR=$BAO_ADDR"
  echo "OPENBAO_TOKEN=$token"
  echo "OPENBAO_ADMIN_TOKEN=$admin_token"
  # The tests run only against an OpenBao named as thrown away after the run (src/testing.rs).
  echo "OPENBAO_THROWAWAY_ADDR=$BAO_ADDR"
} >>"${GITHUB_ENV:?}"
