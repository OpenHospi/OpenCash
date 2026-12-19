<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# OpenBao: setup and restore runbook

OpenBao holds one Transit key per vereniging, which wraps that vereniging's
data key (`docs/ARCHITECTURE.md` 4.1). This page records how the key server
is set up and how you rebuild it from a snapshot and the offline unseal key.
It follows the OWASP Secrets Management Cheat Sheet §2.9 ("Downtime,
Break-glass, Backup and Restore") and the OpenBao 2.7 documentation; every
command below ran against OpenBao 2.7.3 in the drill at the end.

## The setup

- **One instance with raft storage.** It runs on the
  app's one server, a CAX21-class Arm server in Falkenstein (FSN1) that also holds the app and
  PostgreSQL (owner, 2026-12-17, 2026-12-19; `docs/ARCHITECTURE.md` 2), also after
  go-live. It moves to its own small server at a moment the owner picks (#367). Only the owner has root
  for now (owner, 2026-12-15).
- **Its own system user.** OpenBao runs as `openbao`, a system user with no
  login shell. Its storage (`/var/lib/openbao`), the unseal key
  (`/etc/openbao/unseal`) and its TLS key are owned by `openbao`, mode 700 for
  the directories and 600 for the files, so the app's user cannot read them.
- **Localhost only.** The listener binds `127.0.0.1`; the firewall has no
  rule for 8200 or 8201. The app reaches it at `https://127.0.0.1:8200`.
  The app refuses to start when `OPENBAO_ADDR` is plain `http`, unless the
  host is a loopback address under `APP_ENV=local` or `testing`, where the
  dev-mode OpenBao of the tests runs (ASVS 5.0 12.3.1, 12.3.3).
- **Static seal.** The server unseals itself after a restart with a 32-byte
  AES-256-GCM key in a file on that server only
  (<https://openbao.org/docs/configuration/seal/static/>). The key never goes
  into a backup.
- **Two offline copies** of the unseal key and the recovery key, both in
  the owner's password manager, in two separate places (two vaults that do
  not share a sign-in or a recovery path), so losing one place leaves the
  other. Which vaults these are is recorded by the owner outside this
  repository. See "The unseal key" for a lost copy and a second holder.
- **A daily snapshot** (`bao operator raft snapshot save`) goes to the
  encrypted backups: a short-lived copy on the server's own disk in
  Falkenstein (FSN1) for a fast restore, and the only off-host copy in a
  Hetzner Object Storage bucket in Nuremberg (NBG1). The local copy is kept
  7 days, the bucket copy 35 days through the bucket's lifecycle rule. Until
  a second bucket is added, a lost server leaves only the Nuremberg copy.
  The bucket has no Object Lock, so the server's bucket key can also delete
  backups; #367 moves the backups to a pull from a separate server with
  Object Lock.
  A snapshot holds the Transit keys encrypted under the seal key, so a
  snapshot without the unseal key opens nothing.
- **No whole-server backup.** Hetzner's Backups and snapshots stay off for
  this server: while it holds the database, the OpenBao storage and the
  unseal key, one such image would hold all three. The database goes to the
  backups as its own encrypted dump; OpenBao only as the raft snapshot.
- **An audit device** logs every request to `/var/log/openbao/audit.log`;
  OpenBao HMACs the tokens and the values in each entry. OpenBao 2.7
  refuses to enable an audit device through the API ("cannot enable audit
  device via API"), so it is declared in the server configuration.
- **An alert on unusual use.** `openbao-watch.timer` runs
  `opencash-bao-watch` every five minutes as `openbao`. It reads the
  response lines (one JSON object per line; OpenBao docs, "Audit Devices",
  "Format") added to the audit log since its last run and fails,
  which mails `ALERT_TO` through `alert@.service`, on any of these:
  - a refusal (`permission denied`), whether a bad token or a path the
    token may not use;
  - a token whose policies are not exactly `opencash-app`,
    `opencash-backup` or `opencash-key-delete`, a root token included;
  - a `sys/` path other than the backup's `sys/storage/raft/snapshot`, so
    `generate-root`, policy, mount and audit changes all alert.

  The mail names the unit only; `journalctl -u openbao-watch.service` shows
  each finding as its reasons, the path and the token's policies, never a
  token or a value. The watch keeps its place in
  `/var/lib/openbao-watch/seen`; after a rotation it reads the rest of
  `audit.log.1` and then the new log from its top. logrotate rotates the log
  every day, keeps 90 days and reloads OpenBao, whose SIGHUP makes the file
  audit device reopen its file (OpenBao docs, "File audit device").
  `scripts/checks/openbao-watch.sh` runs it on sample lines in CI.
- **A snapshot right after each new vereniging key.** When the watch sees a
  successful create of `transit/keys/vereniging-*`, it leaves
  `/var/lib/openbao-watch/new-key`; `openbao-snapshot.path` then starts
  `backup.service`, which removes the mark before its snapshot, so a key
  made during that run starts one more.
  This is the control the ASVS 13.3.3 deviation records.

### Server configuration

```hcl
storage "raft" {
  path    = "/var/lib/openbao/data"
  node_id = "bao-1"
}

listener "tcp" {
  address       = "127.0.0.1:8200"
  tls_cert_file = "/etc/openbao/tls/server.crt"
  tls_key_file  = "/etc/openbao/tls/server.key"
}

seal "static" {
  current_key_id = "unseal-1"
  current_key    = "file:///etc/openbao/unseal/unseal-1.key"
}

audit "file" "file" {
  options {
    file_path = "/var/log/openbao/audit.log"
  }
}

api_addr     = "https://127.0.0.1:8200"
cluster_addr = "https://127.0.0.1:8201"
```

Make the key with `openssl rand -out /etc/openbao/unseal/unseal-1.key 32`,
readable by the `openbao` user only, and make the two offline copies before
the first start.

### First start

```sh
bao operator init -recovery-shares=1 -recovery-threshold=1
bao secrets enable transit
bao policy write opencash-app opencash-app.hcl
bao policy write opencash-key-delete opencash-key-delete.hcl
bao token create -policy=opencash-app -no-default-policy -orphan -period=768h
bao token create -policy=opencash-key-delete -no-default-policy -orphan -period=768h
```

With a static seal, `init` hands out recovery keys instead of unseal keys
(five shares by default). One share matches the decision of no Shamir
scheme; it goes offline with the unseal key. Revoke the root token once the
policies exist (`bao token revoke -self`).

### A new root token

A new root token needs the recovery key. Since OpenBao 2.6.0 `bao operator
generate-root` calls the authenticated `/sys/generate-root-token`, which
needs a token, and since 2.5.3 the listener's
`disable_unauthed_generate_root_endpoints` defaults to true, which turns the
unauthenticated `/sys/generate-root` off (OpenBao docs, `operator
generate-root` and the tcp listener parameters). With every root token
revoked, only the legacy endpoints are left, and the generate-root API page
advises turning them on only for the time a new root token takes.

`sudo opencash-bao-root [command ...]` does this on the server, in a
terminal (`ssh -t opencash sudo opencash-bao-root`):

1. It turns `disable_unauthed_generate_root_endpoints` off in the tcp
   listener and restarts OpenBao, which the static seal unseals.
2. It asks for the recovery key without echo, makes the root token through
   `/sys/generate-root` and decodes it itself (base64 of the token XOR the
   one-time password; the 2.7 CLI's `-decode` calls the authenticated
   status endpoint first).
3. It puts the configuration back and restarts OpenBao at once, and again
   on every exit.
4. It revokes every other root token, which a failed earlier run can leave.
5. It runs the command with the token in `BAO_TOKEN`, or opens a shell, and
   revokes the token when that ends.

It prints no token and no key. `opencash-bao-watch` alerts on every request
of the root token, the script's own lookup included, so a run always mails
`ALERT_TO`.

### The app's token

The app calls these paths (`src/encryption.rs`): it creates and rotates a
vereniging's key, asks for a wrapped data key, unwraps it and rewraps it under
the newest key version. It cannot delete a key: its policy allows no
`delete`, and on the key's `config` path only the `type` parameter, so not
`deletion_allowed`. Its token carries this policy and nothing else
(`deploy/hetzner/root/etc/opencash/openbao/opencash-app.hcl`):

```hcl
path "transit/keys/vereniging-*" {
  capabilities = ["update"]
  allowed_parameters = {
    "type" = ["aes256-gcm96"]
  }
}
path "transit/datakey/wrapped/vereniging-*" {
  capabilities = ["update"]
  allowed_parameters = {
    "bits" = []
  }
}
path "transit/decrypt/vereniging-*" {
  capabilities = ["update"]
  allowed_parameters = {
    "ciphertext" = []
  }
}
path "transit/rewrap/vereniging-*" {
  capabilities = ["update"]
  allowed_parameters = {
    "ciphertext" = []
  }
}
path "auth/token/renew-self" {
  capabilities = ["update"]
}
```

### The deletion token

Only `key-deletion.service` deletes a vereniging's key, once a day, by running
`opencash vereniging:delete-departed` as its own system user `opencash-keys`
(#809). Its token is in `/etc/opencash/key-deletion.env` (600, root), which
systemd reads for that unit alone, so the app's user `opencash` reads it
neither from the file nor from the process's environment. The token carries
`opencash-key-delete.hcl`: `update` with only `deletion_allowed` and `delete`
on `transit/keys/vereniging-*` (a glob is a prefix match, so it covers the
key's `config` path; OpenBao docs, "Policies"), and `renew-self`. It reads
nothing.

The command deletes a key only after the database function
`start_exit_deletion` wrote the admin record `key_deleted` in the same
transaction, and that function allows at most three in 24 hours. The app's
user cannot write that record itself. A test writes both policies from these
files into the throwaway OpenBao and checks that the app's token gets a 403
on the deletion and the deletion token succeeds
(`encryption::only_the_deletion_token_deletes_a_key`).

### Renewing the tokens

The app's, the deletion's and the backup's tokens are periodic orphan tokens
with a period of 768 hours. Each renewal resets the TTL to the period, and a token that
goes a whole period without one expires (OpenBao docs, "Tokens", "Periodic
tokens"; API `POST /auth/token/renew-self`). Both are made with
`-no-default-policy`, so each policy grants `update` on
`auth/token/renew-self` and nothing more of the token store.

- The app's scheduler calls `renew-self` once a day (`src/console/mod.rs`).
  A refused renewal fails `schedule:run`, so `opencash-schedule.service`
  fails and mails `ALERT_TO`.
- `vereniging:delete-departed` renews the deletion token at each daily run;
  a refused renewal fails `key-deletion.service`, which mails `ALERT_TO`.
- `opencash-backup` runs `bao token renew` before the snapshot, every night;
  a refused renewal fails `backup.service`, which mails `ALERT_TO`.

A token reads its policy by name at each request, so a policy written
again (`bao policy write opencash-app opencash-app.hcl`) applies to the
running token without a new token or a restart.

Every token is made with an explicit `-policy` and `-no-default-policy`. A
token made without a policy list inherits every policy of the token that
creates it ("The generated token will inherit all policies and permissions
of the currently authenticated token unless you explicitly define a subset
list policies to assign to the token", OpenBao docs, `token create`), so a
token made by the root token without one is a second root token.

What the drill showed about this policy:

- Transit creates a key on an `update`; a policy with only `create` on
  `transit/keys/vereniging-*` gets a 403 on the create.
- A trailing `*` also matches the key's sub-paths (`config`, `rotate`,
  `trim`). Without `allowed_parameters` the app token could set
  `exportable=true` through `config`; the drill did exactly that. With the
  parameter list that write gets a 403, and so does `deletion_allowed=false`
  or any other `config` parameter; only `deletion_allowed="true"` passes.
  The value is compared as a string, so the app sends the string `"true"`;
  a JSON `true` gets a 403 (checked against OpenBao 2.7.3). A `rotate`
  takes no parameters and stays allowed; it adds a key version and removes
  none.
- A `*` in the middle of a path (`transit/keys/vereniging-*/*`) does not
  match: OpenBao globs only at the end.
- `allowed_parameters` compares values as strings, so `"bits" = [512]`
  refuses the app's JSON number 512; the policy allows any `bits`.
- The token cannot read a key, encrypt, export, ask for a plaintext data
  key, or touch a key whose name does not start with `vereniging-` (each
  checked: 403). It cannot set `deletion_allowed` or delete a key
  (checked: 403, `encryption::only_the_deletion_token_deletes_a_key`).

### Rotating a vereniging's keys

Two console commands queue the work; the app keeps serving the vereniging
while it runs (OWASP Key Management Cheat Sheet, "Cryptoperiods and
Rotation").

- `keys:rotate <vereniging>` adds a version to the Transit key and rewraps
  the stored data key under it. The data key and every field stay as they
  are. Older versions still decrypt, because `min_decryption_version` stays
  at 1; the app token cannot change it. To retire the old versions, the
  owner raises `min_decryption_version` with a short-lived token once every
  wrapped key in `data_keys` names the newest version.
- `keys:replace <vereniging>` asks Transit for a new data key, makes it
  current and keeps the old one in `data_keys.retiring`. It re-encrypts every
  encrypted column and the files of every document in the file storage, and
  rebuilds the e-mail blind index, 100 rows per
  transaction, with an audit record per batch and one per posted entry. A
  finishing run, queued for fifteen minutes later, moves whatever a request
  wrote under the old key in between. It drops the old key only after a
  clean pass, at least fifteen minutes after the swap, and only while
  `data_keys.retiring_since` still names the swap it saw, so a run left over
  from an earlier replacement never drops a newer key. A request that
  unwrapped the keys just before the swap may fail once with a 500 on a row
  already moved; the next request reads it. A value that neither
  key opens stops the job and leaves the old key in place; nothing becomes
  unreadable. No queued job carries ciphertext, so the queue may hold jobs
  of the vereniging while it runs.

The batches of posted entries and linked documents run as the database
user `opencash_rekey` (`database/roles.sql`), the only one their triggers
let rewrite ciphertext. Give it its own password on the server and set
`DB_REKEY_URL` for the app, with `sslmode=verify-full`, before the first
`keys:replace`.

Both jobs run again safely after a failure, and both write their audit
records with the job id as the source.

### Deleting a key at exit

The key of a vereniging goes first when it leaves (`docs/ARCHITECTURE.md`
4.11). `key-deletion.service` deletes it by itself at 03:30, every day, for
each vereniging whose read-only days passed (30 after the end date, 90
after a vereffening ended or after `vereniging:liquidated` recorded it,
whichever is later), unless the stichting's bestuur recorded a hold (4.14).
In one database transaction a function of the schema owner takes the exit
deletion's lock, which a hold takes too, checks the days and the hold again
and writes a `key_deleted` record in the admin chain; the command then
sends the two requests below with the deletion token and commits only when
OpenBao accepts:

```sh
bao write "transit/keys/vereniging-$id/config" deletion_allowed=true
bao delete "transit/keys/vereniging-$id"
```

Then it deletes the documents, the vereniging's queued jobs and its rows,
and queues the confirmation of verwerkersovereenkomst art. 16 lid 4, which
says the backups expire within 35 days. A step that fails is finished by
the next day's run; a backup restored later brings the vereniging back,
and the next run deletes it again.

What limits a compromised app:

- **The app cannot delete a key.** Its token's policy refuses it; only the
  deletion token can, and only `key-deletion.service` reads that token, as
  the user `opencash-keys`. The app's user `opencash` cannot read the file
  or that process's environment.
- **Only for a vereniging that left.** The command deletes a key only in
  the transaction of a `key_deleted` record, which the database writes only
  for a vereniging whose days passed and that no hold keeps; the app's
  database user cannot write that record itself.
- **At most 3 keys in 24 hours.** The database counts the `key_deleted`
  records; a fourth vereniging waits for the next run, and the run fails,
  so `key-deletion.service` mails `ALERT_TO`.
- **Every deleted key alerts.** `opencash-bao-watch` reports each `delete`
  on `transit/keys/` as "key deleted"; compare it with the admin chain.
- **Recovery from the snapshot.** A key deleted by mistake comes back from
  the OpenBao snapshot of the night before, kept 35 days (restore runbook
  below).

The residual risk: whoever has root on the server can read the deletion
token and destroy keys; the snapshot restores them.

After a change to `opencash-app.hcl` or `opencash-key-delete.hcl`, write it
again on the server; the running token picks it up at its next request:

```sh
bao policy write opencash-app /etc/openbao/policies/opencash-app.hcl
bao policy write opencash-key-delete /etc/openbao/policies/opencash-key-delete.hcl
```

### A key left by a failed `vereniging:create`

`vereniging:create` makes the Transit key before it stores anything of the
vereniging. When the founding fails after that, the key stays and wraps
nothing, because the app's token cannot delete it; the command says so with
the founding error. Delete it with the two requests above and the deletion
token, or leave it.

## Restore runbook

Use this when the key server is lost or its storage is damaged. Until it is
back, the app answers 503 on every page that reads encrypted fields.

1. **Open the bucket to the host that restores.** The backup bucket
   answers only the server's own addresses (`deploy/hetzner/README.md`,
   step 10.4). On any other host, reset the bucket's policy first (Hetzner
   Console, "Reset visibility/policy", Private), wait 15 minutes, and apply
   the policy again for the new server's addresses once the restore is done.
2. **Get the inputs.** The newest snapshot from the backups (check its
   sha256 against the backup's record) and one offline copy of the unseal
   key. The recovery key is needed only to make a new root token.
3. **Build the server.** The same OpenBao version on the server that will
   run it (for now the app's server, rebuilt if it was lost), the
   configuration above, the `openbao` user, and the unseal key at its path,
   mode 600, owned by `openbao`.
4. **Start it and initialise it.** `bao operator init -recovery-shares=1
   -recovery-threshold=1`. This fresh cluster exists only to receive the
   snapshot; its root token is used once in the next step.
5. **Restore.** `bao operator raft snapshot restore -force <snapshot>`. The
   storage, the Transit keys, the policies and the tokens of the snapshot
   come back, so the app's own token works again. `-force` is needed because
   the snapshot comes from another cluster.
6. **Check.** `bao status` shows `Sealed false`; `bao list transit/keys`
   lists the verenigingen; `bao audit list` shows `file/`. Restart the
   server once and check that it unseals itself.
7. **Point the app at it.** Set `OPENBAO_ADDR` if the address changed and
   restart the app. Sign in as a test member and open a page with encrypted
   fields.
8. **Record it.** Write the date, the snapshot used and the time it took on
   the tracker issue of the incident.

A request made after the snapshot was taken is lost: a vereniging created
after it has a wrapped data key in the database whose Transit key is not in
OpenBao. The snapshot after each new key keeps that window short: up to
five minutes until the watch runs, plus the backup's own run, about a
minute. A failed backup alerts and leaves the window open until the next
one succeeds; start it by hand with `systemctl start backup.service`. List
the verenigingen in the window (`data_keys` rows newer than the snapshot):
their encrypted fields cannot be read. The OpenCash team mails each of
their bestuur the same day:

- their administration was made on `<date>` at `<time>`, minutes before a
  server failure that OpenCash restored from its backup;
- the key that protects its encrypted fields was made after that backup and
  is lost, so the names, descriptions and IBANs entered in those minutes
  cannot be read again; amounts, dates and accounts are intact;
- they sign up again with the same KvK number, after the team removed the
  unreadable administration, and nothing else of theirs is affected.

## The unseal key

- **One copy lost (a place is gone, a copy is damaged or may be seen by
  someone else):** make a new key and rotate to it, then destroy every copy
  of the old one. A copy that may be in other hands is a compromised key,
  not a lost one, so rotate either way.

  ```hcl
  seal "static" {
    current_key_id  = "unseal-2"
    current_key     = "file:///etc/openbao/unseal/unseal-2.key"
    previous_key_id = "unseal-1"
    previous_key    = "file:///etc/openbao/unseal/unseal-1.key"
  }
  ```

  Restart the server, check `bao status`, take a snapshot, make the two
  offline copies of `unseal-2`, then remove `previous_key` and restart once
  more. Snapshots made before the rotation still need `unseal-1`: keep its
  copies until the last of those snapshots expires (35 days), then destroy
  them.
- **Both copies and the server lost:** every encrypted field of every
  vereniging is unreadable for good (`docs/ARCHITECTURE.md` 4.1). Each
  vereniging keeps its own export (4.11).
- **One password-manager place lost** (a vault locked out, deleted or
  possibly read by someone else): treat it as a lost copy above. Rotate the
  unseal key, make a new recovery key with `bao operator rekey -target=recovery`
  (with the current recovery key from the other place), and store both new
  keys in the remaining place and in a new second place before the old
  copies are destroyed.
- **A second key holder:** the owner chooses the person and shares the
  entry with them in a password manager place of their own, or hands over a
  copy in person; never in chat, mail or a repository. Root on the server is a separate grant. Who holds a copy is
  recorded on the owner's offline list, never in this repository. Whether
  a second holder also holds the recovery key is open (owner question on
  #96).

## Restore drill

Followed on 2026-12-16 on a laptop, with OpenBao 2.7.3 (darwin arm64,
checksum checked against the release's `checksums.txt`), raft storage and a
static seal, steps 2 to 5:

- set up as above, made Transit keys `vereniging-1` and `vereniging-2`,
  a wrapped 512-bit data key, and the snapshot;
- moved the storage away, started an empty server with the same unseal
  key, initialised it, restored the snapshot with `-force`;
- the app's token from before the loss unwrapped the data key to the same
  bytes; both keys and the audit device were back;
- restarted without the key file: the server refused to start ("Error
  configuring seal"); with the file back it unsealed itself;
- the audit log held the requests with every token and value HMAC-ed.

The drill did not run on a Hetzner server, did not measure the time to
restore a full backup, and did not cover TLS on the listener. A drill on
the production server is still to do.
