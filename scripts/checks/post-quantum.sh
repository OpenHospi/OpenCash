#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: AGPL-3.0-only
# The post-quantum guard (no specification governs the guard itself: our own
# design). OpenCash's requirement is that every key exchange and signature it
# relies on stays safe against a quantum adversary: ML-KEM (NIST FIPS 203) or
# a hybrid with it for key establishment, ML-DSA (FIPS 204) or SLH-DSA
# (FIPS 205) or a hybrid with them for signatures. A classical-only primitive
# is a finding unless its line, or the line above it, carries
# `pq-exempt: <reason>`.
#
# The guard reads three things:
#   1. First-party code (src/, tests/, database/, resources/js/, build.rs):
#      no classical-only asymmetric primitive by name (RSA, ECDSA, ECDH,
#      Ed25519, X25519, P-256/P-384, secp256k1, and the Web Crypto names).
#   2. Cargo.toml: no direct dependency on a classical-only asymmetric crate
#      (rsa, p256, p384, p521, ecdsa, ed25519-dalek, x25519-dalek, k256), nor
#      on ring, whose rustls provider offers no ML-KEM group.
#   3. The TLS provider: when rustls is in Cargo.lock, aws-lc-rs is too, and
#      something installs `rustls::crypto::aws_lc_rs` as the process default
#      before anything builds a TLS client: src/ itself, or laravel-rust-core
#      0.4 or later, which installs it when the application is created
#      (`tls::install_crypto_provider`). Only that provider negotiates the
#      X25519MLKEM768 hybrid group. This part warns by default and fails
#      under --strict.
#
# Usage:
#   scripts/checks/post-quantum.sh              parts 1 and 2 fail, part 3 warns
#   scripts/checks/post-quantum.sh --strict     every part fails
#   scripts/checks/post-quantum.sh --self-test
#
# Exit 0 when clean, 1 on a finding, 2 on a usage error.
set -euo pipefail

readonly CODE_DIRS=(src tests database resources/js build.rs)
# Rust paths and type names, and the Web Crypto algorithm names.
readonly CODE_RE='\b(rsa::|RsaPrivateKey|RsaPublicKey|p256::|p384::|p521::|k256::|ecdsa::|EcdsaKeyPair|ed25519_dalek|x25519_dalek|Ed25519KeyPair|ring::agreement|ring::signature|secp256k1)\b|"(RSA-OAEP|RSA-PSS|RSASSA-PKCS1-v1_5|ECDSA|ECDH|Ed25519|X25519)"'
readonly CRATE_RE='^(rsa|p256|p384|p521|k256|ecdsa|ed25519-dalek|x25519-dalek|ring)[[:space:]]*='

# code_findings <tree>: `file:line` of every unexempted primitive in the code.
code_findings() {
  local tree="$1" dir present=()
  for dir in "${CODE_DIRS[@]}"; do
    if [[ -e "$tree/$dir" ]]; then present+=("$dir"); fi
  done
  [[ "${#present[@]}" -gt 0 ]] || return 0
  (cd "$tree" && grep -rnEI "$CODE_RE" -- "${present[@]}" 2>/dev/null || true) |
    while IFS=: read -r file line _; do
      exempt "$tree/$file" "$line" || echo "$file:$line"
    done
}

# crate_findings <tree>: every direct dependency on a refused crate.
crate_findings() {
  local tree="$1" line number
  [[ -f "$tree/Cargo.toml" ]] || return 0
  { grep -nE "$CRATE_RE" "$tree/Cargo.toml" || true; } | while IFS=: read -r number line; do
    exempt "$tree/Cargo.toml" "$number" || echo "Cargo.toml:$number: ${line%%=*}"
  done
}

# exempt <file> <line>: the line or the one above carries `pq-exempt: <reason>`.
exempt() {
  local file="$1" line="$2" from
  from=$((line > 1 ? line - 1 : 1))
  sed -n "${from},${line}p" "$file" | grep -E 'pq-exempt: [^[:space:]]' >/dev/null
}

# framework_installs <tree>: Cargo.lock resolves laravel-rust-core 0.4 or later.
framework_installs() {
  local version
  version="$(awk '/^name = "laravel-rust-core"$/ { getline; gsub(/"/, "", $3); print $3; exit }' "$1/Cargo.lock")"
  [[ "$version" =~ ^([0-9]+)\.([0-9]+)\. ]] || return 1
  ((BASH_REMATCH[1] > 0 || BASH_REMATCH[2] >= 4))
}

# provider_finding <tree>: rustls without the aws-lc-rs provider installed.
provider_finding() {
  local tree="$1"
  [[ -f "$tree/Cargo.lock" ]] || return 0
  grep -qx 'name = "rustls"' "$tree/Cargo.lock" || return 0
  if ! grep -qx 'name = "aws-lc-rs"' "$tree/Cargo.lock"; then
    echo "Cargo.lock: rustls is linked without the aws-lc-rs provider, so TLS negotiates no ML-KEM hybrid group (X25519MLKEM768)"
  elif ! framework_installs "$tree" &&
    ! grep -rqE 'aws_lc_rs::default_provider\(\)[[:space:]]*\.install_default|aws_lc_rs::DEFAULT_PROVIDER|prefer_post_quantum' "$tree/src" 2>/dev/null; then
    echo "src/: no code installs rustls::crypto::aws_lc_rs as the default provider, so the framework falls back to ring, which negotiates no ML-KEM hybrid group (X25519MLKEM768)"
  fi
}

check() {
  local tree="$1" strict="$2" code crates provider failed=0
  code="$(code_findings "$tree")"
  crates="$(crate_findings "$tree")"
  provider="$(provider_finding "$tree")"
  if [[ -n "$code" ]]; then
    echo "post-quantum: classical-only asymmetric cryptography in first-party code:" >&2
    local -a lines_code
    mapfile -t lines_code <<<"$code"
    printf '  %s\n' "${lines_code[@]}" >&2
    failed=1
  fi
  if [[ -n "$crates" ]]; then
    echo "post-quantum: a direct dependency on a classical-only or non-ML-KEM crypto crate:" >&2
    local -a lines_crates
    mapfile -t lines_crates <<<"$crates"
    printf '  %s\n' "${lines_crates[@]}" >&2
    failed=1
  fi
  if [[ -n "$provider" ]]; then
    if [[ "$strict" -eq 1 ]]; then
      echo "post-quantum: $provider" >&2
      failed=1
    else
      echo "::warning::post-quantum: $provider"
    fi
  fi
  if [[ "$failed" -eq 1 ]]; then
    echo "use ML-KEM or ML-DSA (or a hybrid with them), or mark the line 'pq-exempt: <reason>' after review." >&2
    return 1
  fi
  echo "post-quantum: OK, no classical-only asymmetric primitive in first-party code or direct dependencies."
}

self_test() {
  local work tree
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  tree="$work/repo"
  mkdir -p "$tree/src" "$tree/resources/js"
  fail() {
    echo "post-quantum: self-test FAILED: $*" >&2
    exit 1
  }
  printf 'fn main() { let _ = "ml-kem"; }\n' >"$tree/src/main.rs"
  printf '[dependencies]\nserde = "1"\n' >"$tree/Cargo.toml"
  printf 'name = "rustls"\nname = "aws-lc-rs"\n' >"$tree/Cargo.lock"
  printf 'fn tls() { let _ = rustls::crypto::aws_lc_rs::default_provider().install_default(); }\n' >"$tree/src/tls.rs"
  check "$tree" 1 >/dev/null 2>&1 || fail "a clean tree was refused"

  refused() {
    local name="$1" strict="$2" want="$3"
    if check "$tree" "$strict" >/dev/null 2>"$work/err"; then
      fail "$name passed"
    fi
    grep -qF -- "$want" "$work/err" || fail "$name: the refusal did not name '$want': $(cat "$work/err")"
  }
  printf 'use rsa::RsaPrivateKey;\n' >"$tree/src/keys.rs"
  refused "an RSA key in Rust" 0 "src/keys.rs:1"
  printf '// pq-exempt: verifies a legacy bank certificate only\nuse rsa::RsaPrivateKey;\n' >"$tree/src/keys.rs"
  check "$tree" 0 >/dev/null 2>&1 || fail "an exempted line was refused"
  printf 'use rsa::RsaPrivateKey; // pq-exempt:\n' >"$tree/src/keys.rs"
  refused "an exemption without a reason" 0 "src/keys.rs:1"
  rm "$tree/src/keys.rs"
  printf 'crypto.subtle.generateKey({ name: "ECDSA" }, true, []);\n' >"$tree/resources/js/sign.ts"
  refused "a Web Crypto ECDSA key" 0 "resources/js/sign.ts:1"
  rm "$tree/resources/js/sign.ts"
  printf '[dependencies]\nring = "0.17"\n' >"$tree/Cargo.toml"
  refused "a direct ring dependency" 0 "Cargo.toml:2: ring"
  printf '[dependencies]\nserde = "1"\n' >"$tree/Cargo.toml"
  printf 'name = "rustls"\nname = "ring"\n' >"$tree/Cargo.lock"
  check "$tree" 0 >"$work/out" 2>&1 || fail "rustls on ring alone failed outside --strict"
  grep -qF '::warning::' "$work/out" || fail "rustls on ring alone did not warn"
  refused "rustls on ring alone under --strict" 1 "without the aws-lc-rs provider"
  printf 'name = "rustls"\nname = "aws-lc-rs"\n' >"$tree/Cargo.lock"
  rm "$tree/src/tls.rs"
  refused "aws-lc-rs linked but never installed, under --strict" 1 "no code installs rustls::crypto::aws_lc_rs"
  printf 'name = "rustls"\nname = "aws-lc-rs"\nname = "laravel-rust-core"\nversion = "0.3.0"\n' >"$tree/Cargo.lock"
  refused "laravel-rust-core 0.3 without an install, under --strict" 1 "no code installs rustls::crypto::aws_lc_rs"
  printf 'name = "rustls"\nname = "aws-lc-rs"\nname = "laravel-rust-core"\nversion = "0.4.0"\n' >"$tree/Cargo.lock"
  check "$tree" 1 >/dev/null 2>&1 || fail "laravel-rust-core 0.4, which installs aws-lc-rs itself, was refused"
  echo "post-quantum: self-test OK (RSA, Web Crypto ECDSA and a ring dependency refused; a reasoned exemption passes, a bare one does not; the provider warns, and fails under --strict unless laravel-rust-core 0.4 or later installs it)."
}

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
case "$#:${1:-}" in
  0:) check "$root" 0 ;;
  1:--strict) check "$root" 1 ;;
  1:--self-test) self_test ;;
  *)
    sed -n '/^# Usage:/,/^$/p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
    ;;
esac
