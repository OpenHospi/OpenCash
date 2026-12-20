#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Runs opencash-backup-files and opencash-restore-files from
# deploy/hetzner/root/ on synthetic sealed files in a temporary folder, with a
# stub aws that keeps the bucket in a folder. Cases: the first set sends every
# file; an unchanged file is not sent again; a rewritten file goes up as a new
# object and a removed one stays while a set lists it; once the lifecycle rule
# removed those sets, prune removes the objects only they listed; a lost state
# sends every file again; a set restores to the same files; a lifecycle rule
# that reaches the objects, a set the bucket does not list and a file name
# outside the ids are refused, and nothing is removed. No specification
# governs it: our own design.
#
# Usage: scripts/checks/backup-files.sh
# Requires: GNU coreutils and findutils, gpg, openssl and jq, as on the server;
# on macOS from Homebrew (brew install coreutils findutils gnupg).
set -euo pipefail

for gnu in {/opt/homebrew,/usr/local}/opt/{coreutils,findutils}/libexec/gnubin; do
  [[ -d $gnu ]] && PATH="$gnu:$PATH"
done
if ! find / -maxdepth 0 -printf "" >/dev/null 2>&1 || ! sha256sum --version >/dev/null 2>&1; then
  echo "backup-files: needs GNU coreutils and findutils, as on the server; on macOS: brew install coreutils findutils" >&2
  exit 1
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
sbin="$root/deploy/hetzner/root/usr/local/sbin"
failures=0
fail() {
  printf 'backup-files: %s\n' "$*" >&2
  failures=$((failures + 1))
}

tmp="$(mktemp -d)"
trap '[[ -n ${KEEP:-} ]] || rm -r -f "$tmp"' EXIT
export STORAGE="$tmp/storage" STATE="$tmp/state" BACKUP_PASSPHRASE="$tmp/passphrase" \
  BUCKET_DIR="$tmp/bucket" LIFECYCLE="$tmp/lifecycle.json" CALLS="$tmp/calls" \
  BACKUP_BUCKET=opencash-backups PATH="$tmp/bin:$PATH"
mkdir -p "$STORAGE/private/documents/7/41" "$STORAGE/private/documents/7/42" \
  "$STORAGE/private/bank-files/7" "$BUCKET_DIR" "$tmp/bin"
printf 'synthetic passphrase\n' >"$BACKUP_PASSPHRASE"
cp "$root/deploy/hetzner/backup-lifecycle.json" "$LIFECYCLE"
head -c 3000 /dev/urandom >"$STORAGE/private/documents/7/41/original"
head -c 2000 /dev/urandom >"$STORAGE/private/documents/7/42/original"
head -c 500 /dev/urandom >"$STORAGE/private/bank-files/7/9"

cat >"$tmp/bin/aws" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
quiet() { [[ $1 == --quiet ]] && shift; printf '%s\n' "$@"; }
case "$1 $2" in
  "s3api get-bucket-lifecycle-configuration") cat "$LIFECYCLE" ;;
  "s3api put-object")
    while (($#)); do
      case $1 in --key) key=$2 ;; --body) body=$2 ;; --content-md5) md5=$2 ;; esac
      shift
    done
    [[ $(openssl md5 -binary "$body" | base64) == "$md5" ]] || { echo "BadDigest" >&2; exit 1; }
    mkdir -p "$(dirname "$BUCKET_DIR/$key")"
    cp "$body" "$BUCKET_DIR/$key"
    echo "put $key" >>"$CALLS"
    echo '{}'
    ;;
  "s3 ls")
    prefix="${4#s3://*/}"
    [[ -d $BUCKET_DIR/$prefix ]] || exit 1
    (cd "$BUCKET_DIR" && find "$prefix" -type f -printf '2026-12-20 03:00:00 %s %p\n')
    ;;
  "s3 cp")
    mapfile -t args < <(quiet "${@:3}")
    cp "$BUCKET_DIR/${args[0]#s3://*/}" "${args[1]}"
    ;;
  "s3 rm")
    mapfile -t args < <(quiet "${@:3}")
    rm "$BUCKET_DIR/${args[0]#s3://*/}"
    echo "rm ${args[0]#s3://*/}" >>"$CALLS"
    ;;
  *) echo "aws stub: $*" >&2; exit 64 ;;
esac
STUB
chmod +x "$tmp/bin/aws"

# Runs a set as opencash-backup does: the list, the set's files.list and SHA256SUMS, the prune.
backup() {
  local stamp="$1"
  : >"$CALLS"
  "$sbin/opencash-backup-files" list "$stamp" "$tmp/files.list" >/dev/null
  mkdir -p "$BUCKET_DIR/opencash/$stamp"
  cp "$tmp/files.list" "$BUCKET_DIR/opencash/$stamp/files.list"
  (cd "$BUCKET_DIR/opencash/$stamp" && sha256sum files.list >SHA256SUMS)
  "$sbin/opencash-backup-files" prune "$stamp" >/dev/null
}
count() { grep -c "^$1 " "$CALLS" || true; }
objects() { find "$BUCKET_DIR/files" -type f | wc -l; }

backup 2026-12-01T030000Z
[[ $(count put) == 3 ]] || fail "the first set sent $(count put) files, not 3"

backup 2026-12-02T030000Z
[[ $(count put) == 0 ]] || fail "an unchanged set sent $(count put) files"

head -c 3000 /dev/urandom >"$STORAGE/private/documents/7/41/original"
touch -d '2026-12-03 01:00' "$STORAGE/private/documents/7/41/original"
rm -r "$STORAGE/private/documents/7/42"
backup 2026-12-03T030000Z
[[ $(count put) == 1 ]] || fail "a rewritten file sent $(count put) objects, not 1"
[[ $(count rm) == 0 ]] || fail "objects older sets still list were removed"
[[ $(objects) == 4 ]] || fail "the bucket holds $(objects) objects, not 4"

# The lifecycle rule removes the first two sets.
rm -r "$BUCKET_DIR/opencash/2026-12-01T030000Z" "$BUCKET_DIR/opencash/2026-12-02T030000Z"
backup 2026-12-04T030000Z
[[ $(count rm) == 2 ]] || fail "prune removed $(count rm) objects, not the 2 only the expired sets listed"
[[ $(objects) == 2 ]] || fail "the bucket holds $(objects) objects, not 2"

rm -r "$STATE/sets"
backup 2026-12-05T030000Z
[[ $(count put) == 2 ]] || fail "a lost state sent $(count put) files, not 2"
[[ $(count rm) == 0 ]] || fail "a lost state removed $(count rm) objects"

"$root/deploy/hetzner/opencash-restore-files" 2026-12-05T030000Z "$tmp/restored" >/dev/null
diff -r "$STORAGE/private" "$tmp/restored" >/dev/null || fail "the restored files differ from the disk"
"$root/deploy/hetzner/opencash-restore-files" 2026-12-03T030000Z "$tmp/restored-3" >/dev/null
[[ -f $tmp/restored-3/documents/7/41/original && ! -e $tmp/restored-3/documents/7/42 ]] ||
  fail "set 2026-12-03 did not restore as it was"
if "$root/deploy/hetzner/opencash-restore-files" 2026-12-05T030000Z "$tmp/restored" 2>/dev/null; then
  fail "a restore into a folder that exists ran"
fi
printf 'x' >>"$BUCKET_DIR/$(cut -f 2 "$BUCKET_DIR/opencash/2026-12-05T030000Z/files.list" | head -n 1)"
if "$root/deploy/hetzner/opencash-restore-files" 2026-12-05T030000Z "$tmp/restored-changed" 2>/dev/null; then
  fail "a changed object restored"
fi

# Refusals that remove nothing.
before="$(objects)"
jq '.Rules[0].Filter.Prefix = ""' "$root/deploy/hetzner/backup-lifecycle.json" >"$LIFECYCLE"
if "$sbin/opencash-backup-files" list 2026-12-06T030000Z "$tmp/files.list" 2>/dev/null; then
  fail "a lifecycle rule over the whole bucket was accepted"
fi
cp "$root/deploy/hetzner/backup-lifecycle.json" "$LIFECYCLE"
if "$sbin/opencash-backup-files" prune 2026-12-07T030000Z 2>/dev/null; then
  fail "prune ran for a set the bucket does not list"
fi
touch "$STORAGE/private/documents/7/41/with space"
if "$sbin/opencash-backup-files" list 2026-12-08T030000Z "$tmp/files.list" 2>/dev/null; then
  fail "a file name outside the ids was accepted"
fi
[[ $(objects) == "$before" ]] || fail "a refusal changed the bucket"

((failures == 0)) || exit 1
echo "backup-files: each file goes up once, kept while a set lists it, and restores"
