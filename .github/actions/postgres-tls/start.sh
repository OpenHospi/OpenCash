#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Starts the test PostgreSQL over verified TLS. A throwaway CA made here signs
# a certificate for localhost alone; an init container copies the certificate,
# its key and a hostssl-only pg_hba.conf into a volume owned by the server's
# user, and the server starts with TLS 1.3 as its minimum (PostgreSQL 18
# documentation, sections 18.9 "Secure TCP/IP Connections with SSL" and 20.1
# "The pg_hba.conf File"). The client verifies the server (sslmode=verify-full),
# as production does.
#
# The certificates use ECDSA P-256: PostgreSQL 18 with OpenSSL 3 offers no
# ML-DSA certificate yet. The key exchange is what a quantum adversary
# records today, and that is negotiated by the client's TLS stack (see
# scripts/checks/post-quantum.sh). The CA lives for this job only.
#
# Usage: IMAGE=<postgres image@digest> DATABASE=<name> start.sh
# Writes DATABASE_URL to $GITHUB_ENV.
set -euo pipefail

: "${IMAGE:?IMAGE names the PostgreSQL image}"
: "${DATABASE:?DATABASE names the database}"
dir="${RUNNER_TEMP:?}/postgres-tls"
mkdir -p "$dir"
cd "$dir"

openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 2 \
  -subj "/CN=OpenCash CI PostgreSQL CA" -keyout ca.key -out ca.crt \
  -addext "basicConstraints=critical,CA:TRUE" \
  -addext "keyUsage=critical,keyCertSign,cRLSign" 2>/dev/null
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
  -subj "/CN=localhost" -keyout server.key -out server.csr 2>/dev/null
printf '%s\n' \
  "subjectAltName=DNS:localhost" \
  "basicConstraints=critical,CA:FALSE" \
  "keyUsage=critical,digitalSignature" \
  "extendedKeyUsage=serverAuth" >server.ext
openssl x509 -req -in server.csr -CA ca.crt -CAkey ca.key -CAcreateserial \
  -days 2 -extfile server.ext -out server.crt 2>/dev/null
# Inside the container the entrypoint connects over the socket; every TCP
# connection must be TLS.
printf '%s\n' "local all all trust" "hostssl all all all trust" >pg_hba.conf
rm -f ca.key server.csr

docker volume create postgres-tls >/dev/null
docker run --rm -v "$dir:/src:ro" -v postgres-tls:/tls --entrypoint sh "$IMAGE" -c \
  'cp /src/server.crt /src/server.key /src/pg_hba.conf /tls/ && chown postgres:postgres /tls/* && chmod 600 /tls/server.key'
docker run -d --name postgres-tls -p 127.0.0.1:5432:5432 \
  -e POSTGRES_HOST_AUTH_METHOD=trust -e POSTGRES_DB="$DATABASE" \
  -v postgres-tls:/tls:ro "$IMAGE" \
  -c ssl=on -c ssl_cert_file=/tls/server.crt -c ssl_key_file=/tls/server.key \
  -c ssl_min_protocol_version=TLSv1.3 -c hba_file=/tls/pg_hba.conf >/dev/null
timeout 120 bash -c 'until docker exec postgres-tls pg_isready -q -U postgres -h localhost; do sleep 1; done'
# The init scripts restart the server once; wait for the database itself.
timeout 60 bash -c "until docker exec postgres-tls psql -U postgres -h localhost -d '$DATABASE' -c 'select 1' >/dev/null 2>&1; do sleep 1; done"

# The application connects as opencash, which owns nothing and bypasses no policy;
# opencash_owner runs the migrations and builds the test databases.
docker exec -i postgres-tls psql -q -U postgres -v ON_ERROR_STOP=1 -f - -c "ALTER ROLE opencash_owner CREATEDB" <"$GITHUB_WORKSPACE/database/roles.sql"
echo "DATABASE_URL=postgres://opencash@localhost:5432/${DATABASE}?sslmode=verify-full&sslrootcert=${dir}/ca.crt" >>"${GITHUB_ENV:?}"
