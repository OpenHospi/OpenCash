<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# OpenBao: setup and restore runbook

OpenBao holds one Transit key per vereniging, which wraps that vereniging's
data key. This runbook covers the key server's setup, its tokens and keys,
and how you rebuild it from a snapshot and the offline unseal key.
`docs/ARCHITECTURE.md` 4.1 records the decision. It follows the OWASP
Secrets Management Cheat Sheet §2.9 ("Downtime, Break-glass, Backup and
Restore") and the OpenBao 2.7 documentation; every command ran against
OpenBao 2.7.3.

## The setup

- **One instance with raft storage, on its own server:** `opencash-openbao`,
  a CAX11 in Falkenstein (FSN1), apart from the app server `OpenCash`
  (owner, 2026-12-19; `docs/ARCHITECTURE.md` 2). Only the owner has root
  there and holds the recovery key; root on each server can be held by
  different people (owner, 2026-12-15, 2026-12-19).
  `deploy/hetzner/openbao/cloud-init.yaml` builds it.
- **Its own system user** `openbao`, with no login shell. It owns the
  storage (`/var/lib/openbao`), the unseal key (`/etc/openbao/unseal`) and
  the TLS key, directories 700 and files 600.
- **On the private network only.** The listener binds `10.0.0.3:8200` on
  the Hetzner network `opencash`. The Hetzner firewall lets only SSH in, and
  `ufw` lets only the app server, `10.0.0.2`, reach port 8200, because a
  Hetzner Cloud Firewall does not filter a private network (Hetzner Docs,
  Firewalls FAQ). The app connects over TLS 1.3, X25519MLKEM768 first, and
  verifies the certificate against the server's own CA, whose name
  constraints allow only `10.0.0.3`, `127.0.0.1` and `openbao.invalid`
  (RFC 5280 4.2.1.10). The app refuses a plain `http` `OPENBAO_ADDR`,
  except on a loopback host under `APP_ENV=local` or `testing` (ASVS 5.0
  12.3.1, 12.3.3).
- **Static seal.** The server unseals itself with a 32-byte AES-256-GCM key
  in a file on the OpenBao server only
  (<https://openbao.org/docs/configuration/seal/static/>). The key never
  goes into a backup or onto the app server.
- **Two offline copies** of the unseal key and the recovery key, in two
  password-manager vaults of the owner that share no sign-in or recovery
  path, recorded outside this repository.
- **A daily snapshot.** `opencash-backup` on the app server takes it with
  the backup token (`GET sys/storage/raft/snapshot`, OpenBao API, "Raft"),
  encrypts it with the database dump, and keeps the newest copy on its disk
  in FSN1 and the only off-host copy in Object Storage in Nuremberg (NBG1)
  for 35 days. The OpenBao server holds no bucket key and no backup
  passphrase. The bucket has no Object Lock, so the app server's bucket key
  can delete backups (#367). A snapshot opens nothing without the unseal
  key.
- **No whole-server backup.** Hetzner Backups and snapshots stay off for
  this server, because an image would hold the storage and the unseal key
  together.
- **An audit device** logs every request to `/var/log/openbao/audit.log`,
  tokens and values HMAC-ed. OpenBao 2.7 refuses to enable one through the
  API, so the server configuration declares it.
- **An alert on unusual use.** `openbao-watch.timer` runs
  `opencash-bao-watch` as `openbao` every five minutes over the new response
  lines of the audit log (OpenBao docs, "Audit Devices", "Format"). It
  fails, and `alert@.service` mails `ALERT_TO`, on a `permission denied`; on
  a token whose policies are not exactly `opencash-app`, `opencash-admin`,
  `opencash-backup` or `opencash-key-delete`, so every root token alerts; and on a `sys/`
  path other than `sys/storage/raft/snapshot`. `journalctl -u
  openbao-watch.service` shows each finding's reasons, path and policies,
  never a token or value. The watch keeps its place in
  `/var/lib/openbao-watch/seen` and finishes `audit.log.1` after a rotation.
  logrotate rotates daily, keeps 90 days and reloads OpenBao, whose SIGHUP
  reopens the file (OpenBao docs, "File audit device").
  `scripts/checks/openbao-watch.sh` runs the watch on sample lines in CI.
- **A snapshot after each new vereniging and each key rotation.** The app
  makes a Transit key before it stores the vereniging, and `keys:rotate`
  adds a version before it rewraps. Each backup first writes every
  vereniging with its key version (`opencash-key-versions`), and every five
  minutes `opencash-backup-new-key` starts a backup when one is new. The
  `sign-in-lookup` and `signup-contacts` keys wait for the nightly run. This is the control the
  ASVS 13.3.3 deviation records.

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
`openssl rand -out /etc/openbao/unseal/unseal-1.key 32`, readable by
`openbao` only.

### First start

The owner runs `ssh -t opencash-openbao sudo opencash-bao-init` in their own
terminal. With the init's root token it runs:

```sh
bao operator init -recovery-shares=1 -recovery-threshold=1
bao secrets enable transit
bao secrets enable -path=audit-anchors -version=1 kv
bao policy write opencash-app /etc/openbao/policies/opencash-app.hcl
bao policy write opencash-admin /etc/openbao/policies/opencash-admin.hcl
bao policy write opencash-backup /etc/openbao/policies/opencash-backup.hcl
bao policy write opencash-key-delete /etc/openbao/policies/opencash-key-delete.hcl
bao token create -policy=opencash-app -no-default-policy -orphan -period=768h
bao token create -policy=opencash-admin -no-default-policy -orphan -period=768h
bao token create -policy=opencash-backup -no-default-policy -orphan -period=768h
bao token create -policy=opencash-key-delete -no-default-policy -orphan -period=768h
bao token revoke -self
```

With a static seal, `init` hands out recovery keys; one share matches the
decision of no Shamir scheme. The four tokens go into
`/root/opencash-tokens.env`, which `opencash-bao-tokens` on the app server
reads from stdin (`deploy/hetzner/README.md`, step 10); then the file is
shredded. The recovery key and the unseal key appear once, on the owner's
terminal only.

### A new root token

A new root token needs the recovery key. Since OpenBao 2.6.0 `bao operator
generate-root` calls the authenticated `/sys/generate-root-token`, and since
2.5.3 `disable_unauthed_generate_root_endpoints` defaults to true (OpenBao
docs, `operator generate-root` and the tcp listener parameters). With every
root token revoked only the legacy endpoints are left, which the API page
advises turning on only while a root token is made.

`sudo opencash-bao-root [command ...]` does this on the OpenBao server, in a
terminal (`ssh -t opencash-openbao sudo opencash-bao-root`):

1. It turns `disable_unauthed_generate_root_endpoints` off and restarts
   OpenBao, which the static seal unseals.
2. It asks for the recovery key without echo, makes the root token through
   `/sys/generate-root` and decodes it itself (the 2.7 CLI's `-decode` calls
   the authenticated status endpoint first).
3. It restores the configuration and restarts OpenBao at once, and again on
   every exit.
4. It revokes every other root token a failed earlier run left.
5. It runs the command with the token in `BAO_TOKEN`, or opens a shell, and
   revokes the token when that ends.

It prints no token and no key. Every run mails `ALERT_TO` through
`opencash-bao-watch`.

### The app's token

The app (`src/encryption.rs`) creates and rotates a vereniging's key, asks
for a wrapped data key, unwraps it and rewraps it under the newest version.
It reads a key's metadata, which holds the creation time of each version
and never the key itself (OpenBao docs, Transit API, "Read key"), so the
audit anchors run sees that a departed vereniging's key is gone. It cannot
delete a key or set `deletion_allowed`. It also makes the
`sign-in-lookup` key and its HMACs, the `signup-contacts` key that seals
the applicant's contact for the review (#1394), and the restore test's
canary document key with one data key, which it never unwraps again. Its token carries only this
policy (`deploy/hetzner/openbao/root/etc/opencash/openbao/opencash-app.hcl`);
the vereniging part reads:

```hcl
path "transit/keys/vereniging-*" {
  capabilities = ["read", "update"]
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

What the drill showed about policies:

- Transit creates a key on an `update`; `create` alone gets a 403.
- A trailing `*` also matches `config`, `rotate` and `trim`. Without
  `allowed_parameters` the token set `exportable=true` through `config`;
  with the list every other `config` parameter gets a 403. A `rotate` adds
  a version and removes none.
- A `*` mid-path (`transit/keys/vereniging-*/*`) matches nothing.
- `allowed_parameters` compares strings: `"bits" = [512]` refuses a JSON
  512, so `bits` is open, and `deletion_allowed` must be sent as `"true"`.
- The token cannot encrypt, export, get a plaintext data key,
  touch a key outside `vereniging-`, or delete one (each a 403;
  `encryption::only_the_deletion_token_deletes_a_key`). Its read of a key
  answers the type and the creation time of each version
  (`encryption::the_app_token_tells_a_kept_key_from_a_deleted_one`).

### The admin's token

Every admin request sends its Transit calls with the token in
`OPENBAO_ADMIN_TOKEN` (`encryption::as_admin`, set by the admin routes'
middleware). Its policy `opencash-admin.hcl` opens the applicant's sealed
contact for the review and renews itself, and nothing else:

```hcl
path "transit/decrypt/signup-contacts" {
  capabilities = ["update"]
  allowed_parameters = {
    "ciphertext" = []
  }
}
path "auth/token/renew-self" {
  capabilities = ["update"]
}
```

So a bug in an admin handler that reaches for a vereniging's key gets a
403, which `opencash-bao-watch` mails as a refusal
(`encryption::an_admin_request_reaches_no_key_of_a_vereniging`, #1435).
The app's own token seals a contact but no longer opens one. A queued job
keeps the app's token: the admin token holds for the request's own task
only. Both tokens sit in `/etc/opencash/app.env`, so this bounds a defect
in admin code, never root on the app server.

### The audit anchors

Every hour the app walks each audit chain and writes its head as a key
`audit-anchors/<chain>/<seq>-<hash>` in a KV version 1 engine
(`src/audit_anchors.rs`, `docs/ARCHITECTURE.md` 4.2). The app's policy
grants only this:

```hcl
path "audit-anchors/*" {
  capabilities = ["create", "list"]
}
```

KV version 1 writes a path that exists only with `update`, so the token can
add an anchor and never overwrite one, delete one or read one back; it lists
them, and the key names carry the seq and hash
(`audit::the_apps_token_cannot_change_or_remove_an_anchor`). No token on
the app server has more. Anchors stay after a vereniging leaves (owner,
2026-12-21).

A failed `audit-anchors` run in `opencash-schedule.service` mails
`ALERT_TO`. Its log names the chain and the first broken record. A broken
chain is an incident: compare the chain with the newest backup and the
anchors (`bao list audit-anchors/<chain>`) before anything else changes.
The run also fails while the engine or the policy is missing.

The run also lists the chains at the top of the engine
(`bao list audit-anchors`). A `vereniging-<id>` chain whose vereniging no
longer exists fails the run unless the admin chain holds the `key_deleted`
record of the exit or rejection deletion (`docs/ARCHITECTURE.md` 4.11) and
the vereniging's Transit key is gone from OpenBao, so the removal of a whole
vereniging outside that flow shows (#1428, #1435). A `key_deleted` record
that the owner of the tables appends does not pass while the key exists.
Root on the app server can read the deletion token and delete the key too;
that deletion lands in the audit log on the OpenBao server, where
`opencash-bao-watch` mails it as `key deleted`. The run lists the
verenigingen and reads the admin chain as the admin's database user, so no
tenant request can call those functions. The log names the chain. Anchors
of an earlier database stay, so rebuilding the database from scratch needs
the owner to empty the engine first, as root:
`bao secrets disable audit-anchors && bao secrets enable -path=audit-anchors -version=1 kv`.

On a server initialised before the anchors (#1410), the owner adds both once.
As `admin` on the OpenBao server, with `o` a copy of
`deploy/hetzner/openbao/root/` of the release:

```sh
sudo install -m 640 -o root -g openbao "$o/etc/opencash/openbao/opencash-app.hcl" /etc/openbao/policies/
sudo install -m 755 "$o/usr/local/sbin/opencash-bao-init" /usr/local/sbin/
sudo opencash-bao-root sh -c 'bao secrets enable -path=audit-anchors -version=1 kv &&
  bao policy write opencash-app /etc/openbao/policies/opencash-app.hcl'
```

The app's token reads its policy at each request, so the next hourly run
anchors every chain.

### The deletion token

Only `key-deletion.service` deletes a key, daily, by running
`opencash vereniging:delete-departed` as the system user `opencash-keys`
(#809). Its token is in `/etc/opencash/key-deletion.env` (600, root), which
systemd reads for that unit alone, so the app's user `opencash` cannot read
it. Its policy `opencash-key-delete.hcl` grants `update` with only
`deletion_allowed` and `delete` on `transit/keys/vereniging-*` (a prefix
match, so it covers `config`; OpenBao docs, "Policies"), plus `renew-self`.

The command deletes a key only after the database function
`start_exit_deletion` wrote the admin record `key_deleted` in the same
transaction, at most three in 24 hours; the app's user cannot write that
record. A test loads both policies into the throwaway OpenBao and checks
that only the deletion token deletes
(`encryption::only_the_deletion_token_deletes_a_key`).

### Renewing the tokens

The four tokens are periodic orphan tokens with a period of 768 hours. A
renewal resets the TTL; a token not renewed within a period expires
(OpenBao docs, "Tokens", "Periodic tokens"; `POST /auth/token/renew-self`).
A refused renewal mails `ALERT_TO` through the failed unit:

- the app's scheduler renews its own and the admin's token daily (`src/console/mod.rs`),
  `opencash-schedule.service`;
- `vereniging:delete-departed` renews at each run, `key-deletion.service`;
- `opencash-backup` runs `bao token renew` nightly, `backup.service`.

A token reads its policy by name at each request, so a policy written again
(`bao policy write opencash-app opencash-app.hcl`) applies without a new
token or a restart. Make every token with an explicit `-policy` and
`-no-default-policy`: without a policy list a token inherits every policy of
its creator (OpenBao docs, `token create`), so a root token would make a
second root token.

### Rotating a vereniging's keys

Two console commands queue the work while the app keeps serving the
vereniging (OWASP Key Management Cheat Sheet, "Cryptoperiods and Rotation").

- `keys:rotate <vereniging>` adds a Transit key version and rewraps the
  data key under it; the fields stay as they are. Older versions still
  decrypt, because `min_decryption_version` stays at 1. To retire them, the
  owner raises it with a short-lived token once every wrapped key in
  `data_keys` names the newest version.
- `keys:replace <vereniging>` makes a new data key current and keeps the
  old one in `data_keys.retiring`. It re-encrypts every encrypted column and
  document file and rebuilds the e-mail blind index, 100 rows per
  transaction, with an audit record per batch and per posted entry. A
  finishing run fifteen minutes later moves what requests wrote under the
  old key meanwhile. The old key is dropped only after a clean pass, at
  least fifteen minutes after the swap, and only while
  `data_keys.retiring_since` names that swap. A request that unwrapped the
  keys just before the swap may fail once with a 500. A value neither key
  opens stops the job and keeps the old key.

Posted entries and linked documents are rewritten as the database user
`opencash_rekey` (`database/roles.sql`), the only one their triggers allow.
Give it its own password and set `DB_REKEY_URL`, with
`sslmode=verify-full`, before the first `keys:replace`. Both jobs are safe
to rerun and audit with the job id as source.

### Deleting a key at exit

A vereniging's key goes first when it leaves (`docs/ARCHITECTURE.md` 4.11
describes the exit, 4.14 the hold). At 03:30 `key-deletion.service` takes
each vereniging whose read-only days passed and that no hold keeps, writes
the `key_deleted` record, and sends these requests with the deletion token,
committing only when OpenBao accepts:

```sh
bao write "transit/keys/vereniging-$id/config" deletion_allowed=true
bao delete "transit/keys/vereniging-$id"
```

A compromised app cannot delete a key: its token refuses, its user cannot
read the deletion token, the database writes `key_deleted` only for a
vereniging that left, and a fourth deletion in 24 hours waits and fails the
run. `opencash-bao-watch` reports each deletion as "key deleted"; compare it
with the admin chain. A key deleted by mistake comes back from the snapshot
of the night before (Restore runbook). Root on the app server can read the
deletion token, and root on the OpenBao server can destroy every key; the
snapshot and the offline unseal key restore them.

After a change to a policy file, write it again with a root token from
`opencash-bao-root`:

```sh
bao policy write opencash-app /etc/openbao/policies/opencash-app.hcl
bao policy write opencash-backup /etc/openbao/policies/opencash-backup.hcl
bao policy write opencash-key-delete /etc/openbao/policies/opencash-key-delete.hcl
```

### A key left by a failed `vereniging:create`

`vereniging:create` makes the Transit key first. When the founding fails
after that, the key wraps nothing and stays, and the command says so.
Delete it with the two requests above and the deletion token, or leave it.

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
   `base64 -d`. The recovery key is needed only for a new root token.
3. **Build the server.** The OpenBao server from
   `deploy/hetzner/openbao/cloud-init.yaml` (`deploy/hetzner/README.md`,
   step 7), on `10.0.0.3`; before OpenBao starts with a new key, stop it,
   put the offline unseal key at `/etc/openbao/unseal/unseal-1.key`, mode
   600, owned by `openbao`, remove `/var/lib/openbao/data/*`, and start it
   again. A rebuilt server has a new CA and host key: install the CA on the
   app server and record the host key (step 9). A new server has a new
   public address: add it to the SMTP relay's allow-list (step 12), then
   run
   `ssh opencash-openbao 'sudo systemctl start alert@relay-test.service; systemctl is-failed alert@relay-test.service'`;
   it prints `inactive`, and a mail reaches `ops@opencash.nl`.
4. **Start it and initialise it.** `bao operator init -recovery-shares=1
   -recovery-threshold=1`. This fresh cluster exists only to receive the
   snapshot; its root token is used once in the next step.
5. **Restore.** `bao operator raft snapshot restore -force <snapshot>`. The
   storage, the Transit keys, the policies and the tokens of the snapshot
   come back, so the app's own token works again. `-force` is needed because
   the snapshot comes from another cluster.
6. **Check.** `bao status` shows `Sealed false`; `bao list transit/keys`
   lists the verenigingen; `bao audit list` shows `file/`. Restart the
   server once and check that it unseals itself. From the app server:

   ```sh
   ssh opencash 'echo | openssl s_client -connect 10.0.0.3:8200 -tls1_3 -groups X25519MLKEM768 -verify_ip 10.0.0.3 \
     -CAfile /usr/local/share/ca-certificates/opencash-openbao-ca.crt 2>&1 | grep -E "Negotiated TLS1.3 group|Verify return code"'
   ssh opencash sudo bash -s <<'SH'
   set -euo pipefail
   app="$(sed -n 's/^OPENBAO_TOKEN=//p' /etc/opencash/app.env)"
   curl -fsS --tlsv1.3 --curves X25519MLKEM768 https://10.0.0.3:8200/v1/sys/health | jq -c '{initialized, sealed}'
   curl -fsS --tlsv1.3 --curves X25519MLKEM768 -H @<(printf 'X-Vault-Token: %s\n' "$app") \
     -X POST https://10.0.0.3:8200/v1/auth/token/renew-self | jq -c '.auth.policies'
   SH
   ```

   Expected: `Negotiated TLS1.3 group: X25519MLKEM768`,
   `Verify return code: 0 (ok)`, `{"initialized":true,"sealed":false}` and
   `["opencash-app"]`.
7. **Point the app at it.** The address stays `https://10.0.0.3:8200`;
   restart the app after a new CA. Sign in as a test member and open a page
   with encrypted fields.
8. **Record it.** Write the date, the snapshot used and the time it took on
   the tracker issue of the incident.

A request made after the snapshot is lost: a vereniging created, or a key
rotated, after it has a wrapped data key whose Transit key version is not in
OpenBao. The snapshot after each new key keeps that window to about six
minutes. A failed backup alerts and keeps the window open; start one by hand
on the app server with `systemctl start backup.service`. List the
verenigingen in the window (`data_keys` rows newer than the snapshot, and
those whose `opencash-key-versions` line names a version the restored key
lacks): their encrypted fields cannot be read. The OpenCash team mails each
of their bestuur the same day:

- their administration was made on `<date>` at `<time>`, minutes before a
  server failure that OpenCash restored from its backup;
- the key that protects its encrypted fields was made after that backup and
  is lost, so the names, descriptions and IBANs entered in those minutes
  cannot be read again; amounts, dates and accounts are intact;
- they sign up again with the same KvK number, after the team removed the
  unreadable administration, and nothing else of theirs is affected.

## The unseal key

- **One copy lost** (a place is gone, a copy is damaged or may be seen by
  someone else): a copy that may be in other hands is compromised, so
  rotate either way. Make a new key, rotate to it, then destroy every copy
  of the old one:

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
  more. Snapshots from before the rotation still need `unseal-1`: keep its
  copies until the last of them expires (35 days), then destroy them.
- **Both copies and the server lost:** every encrypted field of every
  vereniging is unreadable for good (`docs/ARCHITECTURE.md` 4.1). Each
  vereniging keeps its own export (4.11).
- **One password-manager place lost** (locked out, deleted or possibly
  read): rotate the unseal key as above, make a new recovery key with
  `bao operator rekey -target=recovery` (with the recovery key from the
  other place), and store both new keys in the remaining place and a new
  second place before destroying the old copies.
- **A second key holder:** the owner chooses the person and shares the
  entry in a password-manager place of their own, or hands over a copy in
  person; never in chat, mail or a repository. Root on either server is a
  separate grant. Who holds a copy is on the owner's offline list. Whether a
  second holder also holds the recovery key is open (owner question on
  #96).

## Restore drill

- **2026-12-16, laptop, OpenBao 2.7.3** (darwin arm64, checksum checked
  against the release's `checksums.txt`), steps 2 to 5: after the storage
  was moved away and the snapshot restored with `-force` into an empty
  server with the same unseal key, the app's old token unwrapped a 512-bit
  data key to the same bytes, and both Transit keys and the audit device
  were back. Without the key file the server refused to start ("Error
  configuring seal"). The audit log held every token and value HMAC-ed.
- **2026-12-19, laptop:** the same steps for the two-server design, with
  TLS 1.3 on the listener and the backup token's API calls
  (`deploy/hetzner/README.md`, "Not tested").
- **Monthly, between the production servers:** `restore-test.service` on
  the app server restores the newest snapshot into a throwaway OpenBao on
  the OpenBao server and decrypts the canary (`deploy/hetzner/README.md`,
  "Backups"). It first passed on production on 2026-12-20 (#367).

Not drilled: a rebuild of the OpenBao server on Hetzner from a snapshot
(steps 1 to 7), and the time a full restore takes.
