#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Makes a development CA and a localhost server certificate for a local
# PostgreSQL, so the app connects with sslmode=verify-full as production does
# (.env.example). Writes into <dir> (default storage/certs/postgres, which git
# ignores):
#
#   ca.crt, ca.key          the development CA; DATABASE_URL's sslrootcert
#   server.crt, server.key  localhost, 127.0.0.1 and ::1, signed by the CA
#   pg_hba.conf             every TCP connection must be TLS (hostssl)
#   tls.conf                the server settings, TLS 1.3 only
#
# Start PostgreSQL with them by adding one line to its postgresql.conf
# (`SHOW config_file;` names it) and restarting it:
#
#   include '<absolute dir>/tls.conf'
#
# or for a cluster of its own: `initdb -D <data> -U postgres --auth=trust`, the
# same include line, then `pg_ctl -D <data> start`. PostgreSQL 18
# documentation, 18.9 "Secure TCP/IP Connections with SSL" and 20.1 "The
# pg_hba.conf File". An existing CA is kept, so a rerun only renews the
# server certificate. ECDSA P-256, as in .github/actions/postgres-tls: PostgreSQL
# 18 with OpenSSL 3 offers no ML-DSA certificate yet.
#
# Usage: scripts/dev/postgres-tls.sh [dir]
set -euo pipefail

dir="${1:-storage/certs/postgres}"
mkdir -p "$dir"
dir="$(cd "$dir" && pwd)"
cd "$dir"
umask 077

if [[ ! -s ca.crt || ! -s ca.key ]]; then
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 3650 \
    -subj "/CN=OpenCash development PostgreSQL CA" -keyout ca.key -out ca.crt \
    -addext "basicConstraints=critical,CA:TRUE" \
    -addext "keyUsage=critical,keyCertSign,cRLSign" 2>/dev/null
fi
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes \
  -subj "/CN=localhost" -keyout server.key -out server.csr 2>/dev/null
printf '%s\n' \
  "subjectAltName=DNS:localhost,IP:127.0.0.1,IP:::1" \
  "basicConstraints=critical,CA:FALSE" \
  "keyUsage=critical,digitalSignature" \
  "extendedKeyUsage=serverAuth" >server.ext
openssl x509 -req -in server.csr -CA ca.crt -CAkey ca.key -CAcreateserial \
  -days 365 -extfile server.ext -out server.crt 2>/dev/null
rm -f server.csr server.ext ca.srl
chmod 644 ca.crt server.crt

# The local socket stays open for psql as postgres; TCP only over TLS.
printf '%s\n' \
  "local     all  all                trust" \
  "hostssl   all  all  127.0.0.1/32  trust" \
  "hostssl   all  all  ::1/128       trust" >pg_hba.conf
printf '%s\n' \
  "ssl = on" \
  "ssl_cert_file = '$dir/server.crt'" \
  "ssl_key_file = '$dir/server.key'" \
  "ssl_min_protocol_version = 'TLSv1.3'" \
  "hba_file = '$dir/pg_hba.conf'" >tls.conf

echo "PostgreSQL TLS files in $dir; add to postgresql.conf: include '$dir/tls.conf'"
