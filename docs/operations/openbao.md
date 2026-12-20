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

- **One instance with raft storage, on its own server.** It runs alone on
  `opencash-openbao`, a CAX11 Arm server in Falkenstein (FSN1), apart from
  the app server `OpenCash`, which holds the app and PostgreSQL (owner,
  2026-12-19; `docs/ARCHITECTURE.md` 2). Root on the OpenBao server and root
  on the app server can be held by different people; only the owner has
  root on the OpenBao server and holds the recovery key (owner, 2026-12-15,
  2026-12-19). `deploy/hetzner/openbao/cloud-init.yaml` builds it.
- **Its own system user.** OpenBao runs as `openbao`, a system user with no
  login shell. Its storage (`/var/lib/openbao`), the unseal key
  (`/etc/openbao/unseal`) and its TLS key are owned by `openbao`, mode 700 for
  the directories and 600 for the files, so the app's user cannot read them.
- **On the private network only.** The listener binds `10.0.0.3:8200` on
  the Hetzner private network `opencash`; the Hetzner firewall lets only SSH
  in from outside, and `ufw` lets only the app server, `10.0.0.2`, reach
  port 8200, because a Hetzner Cloud Firewall does not filter a private
  network (Hetzner Docs, Firewalls FAQ). The app reaches it at
  `https://10.0.0.3:8200` over TLS 1.3, X25519MLKEM768 first, and verifies
  its certificate against the OpenBao server's own CA, whose name
  constraints let it sign only `10.0.0.3`, `127.0.0.1` and
  `openbao.invalid` (RFC 5280 4.2.1.10). The app refuses to start when
  `OPENBAO_ADDR` is plain `http`, unless the host is a loopback address
  under `APP_ENV=local` or `testing`, where the dev-mode OpenBao of the
  tests runs (ASVS 5.0 12.3.1, 12.3.3).
- **Static seal.** The server unseals itself after a restart with a 32-byte
  AES-256-GCM key in a file on the OpenBao server only
  (<https://openbao.org/docs/configuration/seal/static/>). The key never goes
  into a backup, and the app server never holds it.
- **Two offline copies** of the unseal key and the recovery key, both in
  the owner's password manager, in two separate places (two vaults that do
  not share a sign-in or a recovery path), so losing one place leaves the
  other. Which vaults these are is recorded by the owner outside this
  repository. See "The unseal key" for a lost copy and a second holder.
- **A daily snapshot** goes to the encrypted backups. The app server's
  `opencash-backup` takes it over the private network with the backup token
  (`GET sys/storage/raft/snapshot`, OpenBao API, "Raft"), encrypts it with
  the database dump and keeps the newest copy on its own disk in
  Falkenstein (FSN1) and the only off-host copy in a Hetzner Object Storage bucket in
  Nuremberg (NBG1) for 35 days, through the bucket's lifecycle rule. The
  OpenBao server holds no bucket key and no backup passphrase. The bucket
  has no Object Lock, so the app server's bucket key can also delete
  backups (#367). A snapshot holds the Transit keys encrypted under the seal
  key, so a snapshot without the unseal key opens nothing.
- **No whole-server backup.** Hetzner's Backups and snapshots stay off for
  the OpenBao server, because one such image would hold the OpenBao storage
  and the unseal key together. OpenBao goes to the backups only as the raft
  snapshot.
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
    `opencash-backup` or `opencash-key-delete`, a root token included, so
    `opencash-bao-init` and `opencash-bao-root` always alert;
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
- **A snapshot right after each new vereniging and each key rotation.**
  Before each snapshot the backup writes each vereniging with the Transit
  key version of its data key (`opencash-key-versions`); the app makes a
  vereniging's Transit key before it stores the vereniging, and
  `keys:rotate` adds a version before it rewraps the data key under it.
  Every five minutes the app server's `opencash-backup-new-key` reads them
  again and starts a backup when a vereniging or a version is new. The `sign-in-lookup` key, made once at the first
  sign-in, waits for the nightly run. This is the control the ASVS 13.3.3
  deviation records.

### Server configuration

```hcl
storage "raft" {
  path    = "/var/lib/openbao/data"
  node_id = "bao-1"
}

listener "tcp" {
  address         = "10.0.0.3:8200"
  cluster_address = "127.0.0.1:8201"
  tls_cert_file   = "/etc/openbao/tls/server.crt"
  tls_key_file    = "/etc/openbao/tls/server.key"
  tls_min_version = "tls13"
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

api_addr      = "https://10.0.0.3:8200"
cluster_addr  = "https://127.0.0.1:8201"
disable_mlock = true
```

`opencash-bao-first-boot` makes the key with
`openssl rand -out /etc/openbao/unseal/unseal-1.key 32`, readable by the
`openbao` user only; `opencash-bao-init` shows it once for the two offline
copies.

### First start

The owner runs `ssh -t opencash-openbao sudo opencash-bao-init` in their own
terminal. It does, with the root token of the init:

```sh
bao operator init -recovery-shares=1 -recovery-threshold=1
bao secrets enable transit
bao policy write opencash-app /etc/openbao/policies/opencash-app.hcl
bao policy write opencash-backup /etc/openbao/policies/opencash-backup.hcl
bao policy write opencash-key-delete /etc/openbao/policies/opencash-key-delete.hcl
bao token create -policy=opencash-app -no-default-policy -orphan -period=768h
bao token create -policy=opencash-backup -no-default-policy -orphan -period=768h
bao token create -policy=opencash-key-delete -no-default-policy -orphan -period=768h
bao token revoke -self
```

With a static seal, `init` hands out recovery keys instead of unseal keys
(five shares by default). One share matches the decision of no Shamir
scheme; it goes offline with the unseal key. The three tokens go into
`/root/opencash-tokens.env` on the OpenBao server, which
`opencash-bao-tokens` on the app server reads from stdin and writes into
the files that use them (`deploy/hetzner/README.md`, step 10); then the file
is shredded. The recovery key and the unseal key appear on the owner's
terminal only, once.

### A new root token

A new root token needs the recovery key. Since OpenBao 2.6.0 `bao operator
generate-root` calls the authenticated `/sys/generate-root-token`, which
needs a token, and since 2.5.3 the listener's
`disable_unauthed_generate_root_endpoints` defaults to true, which turns the
unauthenticated `/sys/generate-root` off (OpenBao docs, `operator
generate-root` and the tcp listener parameters). With every root token
revoked, only the legacy endpoints are left, and the generate-root API page
advises turning them on only for the time a new root token takes.

`sudo opencash-bao-root [command ...]` does this on the OpenBao server, in a
terminal (`ssh -t opencash-openbao sudo opencash-bao-root`):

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
let rewrite ciphertext. Give it its own password on the app server and set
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

The residual risk: whoever has root on the app server can read the deletion
token and destroy keys; the snapshot restores them. Root on the OpenBao
server can destroy every key and the storage at once; the snapshot and the
offline unseal key restore them.

After a change to a policy file, write it again on the OpenBao server with a
root token from `opencash-bao-root`; the running token picks it up at its
next request:

```sh
bao policy write opencash-app /etc/openbao/policies/opencash-app.hcl
bao policy write opencash-backup /etc/openbao/policies/opencash-backup.hcl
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

1. **Get the snapshot.** On the app server, decrypt `openbao.snap.gpg` of
   the newest backup (`deploy/hetzner/README.md`, "Restore", after checking
   its `SHA256SUMS`), copy it to the OpenBao server through your own machine
   and remove the decrypted copy on the app server. A lost app server is
   rebuilt first, or the bucket's policy is reset for the host that reads
   it (Hetzner Console, "Reset visibility/policy", Private; wait 15 minutes
   and apply the policy for the new address afterwards).
2. **Get the unseal key.** One offline copy, back in its file with
   `base64 -d`. The recovery key is needed only to make a new root token.
3. **Build the server.** The OpenBao server from
   `deploy/hetzner/openbao/cloud-init.yaml` (`deploy/hetzner/README.md`,
   step 7), on `10.0.0.3`; before OpenBao starts with a new key, stop it,
   put the offline unseal key at `/etc/openbao/unseal/unseal-1.key`, mode
   600, owned by `openbao`, remove `/var/lib/openbao/data/*`, and start it
   again. A rebuilt server has a new CA: install it on the app server and
   record the new host key (step 9).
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
7. **Point the app at it.** The address stays `https://10.0.0.3:8200`;
   restart the app after a new CA. Sign in as a test member and open a page
   with encrypted fields.
8. **Record it.** Write the date, the snapshot used and the time it took on
   the tracker issue of the incident.

A request made after the snapshot was taken is lost: a vereniging created
after it, or one whose key `keys:rotate` rotated after it, has a wrapped
data key in the database whose Transit key version is not in OpenBao. The
snapshot after each new vereniging and each rotation keeps that window short: up to
five minutes until `opencash-backup-new-key` runs, plus the backup's own
run, about a minute. A failed backup alerts and leaves the window open until
the next one succeeds; start it by hand on the app server with
`systemctl start backup.service`. List
the verenigingen in the window (`data_keys` rows newer than the snapshot,
and those whose `opencash-key-versions` line names a version the restored
key lacks): their encrypted fields cannot be read. The OpenCash team mails each of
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
  copy in person; never in chat, mail or a repository. Root on either server is a separate grant. Who holds a copy is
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

The drill did not run on a Hetzner server and did not measure the time to
restore a full backup. On 2026-12-19 the same steps ran again with OpenBao
2.7.3 on a laptop for the two-server design (`deploy/hetzner/README.md`,
"Not tested"), with TLS 1.3 on the listener and the backup token's API
calls; a drill between the two production servers follows the move
(`docs/operations/openbao-move.md`).
