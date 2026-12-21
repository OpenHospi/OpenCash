<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# OpenCash on two Hetzner servers

The runbook for the two Arm64 servers in Falkenstein (FSN1) that run
OpenCash. The hosting decision is in `docs/ARCHITECTURE.md` 2 and 4.1, the
OpenBao design in `docs/operations/openbao.md`.

- `OpenCash`, a CAX21: the app, its queue worker, scheduler and SSR server,
  PostgreSQL 18 and the backups. `cloud-init.yaml` builds it, every file it
  gets is in `root/`.
- `opencash-openbao`, a CAX11: OpenBao alone, with its unseal key, which no
  other server and no backup holds. `openbao/cloud-init.yaml` builds it,
  every file it gets is in `openbao/root/`.

Both run Ubuntu 26.04 LTS and share the private network `opencash`
(`10.0.0.0/24`, zone `eu-central`): the app server is `10.0.0.2`, the OpenBao
server `10.0.0.3`, fixed in the files. OpenBao listens only on
`10.0.0.3:8200`. The OpenBao server's Hetzner firewall lets only SSH in, and
its `ufw` lets only `10.0.0.2` reach port 8200, because a Hetzner Cloud
Firewall does not filter the private network (Hetzner Docs, Firewalls FAQ).
`.github/workflows/deploy.yml` puts a release on the app server.

In both trees a file sits under its path on the server (`root/etc/...` is
`/etc/...`); a file both servers get alike is a link from `openbao/root/` to
`root/`. `scripts/checks/cloud-init.sh --write` packs each tree into
`files.tar.xz` inside its cloud-init file; the first boot checks its sha256,
unpacks it over `/` and runs `opencash-first-boot` or
`opencash-bao-first-boot`. Hetzner takes at most 32 KiB of user data (Hetzner
Cloud API, "Create a Server", `user_data`); the check holds each file within
28 KiB. Backups go to a copy on the app server and to the bucket
`opencash-backups` in Object Storage in Nuremberg (NBG1).

## What runs where

### The app server

| Part | How | Listens on |
|---|---|---|
| nginx | Ubuntu package; serves `opencash.nl` (the site), `app.opencash.nl` (the vereniging's app) and `admin.opencash.nl` to the app and redirects `www` to the apex; TLS 1.3 with X25519MLKEM768 first, X25519 and P-256 as fallback; a Let's Encrypt ECDSA certificate; an access log with the fields of the combined format but no query string, and an error log of level `warn`, both deleted after 14 days (#662, #682) | 80, 443 |
| `opencash-web.service` | the release binary, user `opencash` | 127.0.0.1:8000 |
| `opencash-queue.service` | `opencash queue:work` | none |
| `opencash-congressus.service` | `opencash queue:work --queue=congressus`: one Congressus job at a time, so the requests of all verenigingen stay paced | none |
| `opencash-ssr.service` | `node bootstrap/ssr/app.js` of the release, Ubuntu's `nodejs`: renders the first page of a visit for the app (`INERTIA_SSR=true`); without it the app renders on the client | 127.0.0.1:13714 |
| `opencash-schedule.timer` | `opencash schedule:run` every minute | none |
| PostgreSQL 18 | Ubuntu package; TLS 1.3 only, X25519MLKEM768 first, scram-sha-256, `hostssl` only | localhost:5432 |
| clamd (`clamav-daemon`) | Ubuntu package, ClamAV 1.5.5: scans every upload the app keeps before it is read, encrypted and stored (`docs/ARCHITECTURE.md` 4.10); `StreamMaxLength 40M`, the socket only for the group `opencash` (mode 660), both from cloud-init's debconf answers; 1,014,161,408 bytes (about 0.95 GiB) with the signatures loaded (`MemoryCurrent` on the production CAX21, 2026-12-20), about twice that while it reloads them (`ConcurrentDatabaseReload`) | `/run/clamav/clamd.ctl` |
| `clamav-freshclam.service` | `freshclam` as a daemon: fetches the signatures 24 times a day and tells clamd to reload them | none |
| `clamd-check.timer` | `opencash-clamd-check` every 15 minutes: fails when clamd does not answer a ping or no signature update landed in the last 48 hours | none |
| `backup.timer` | `opencash-backup` at 02:30 | none |
| `backup-new-key.timer` | `opencash-backup-new-key` every five minutes: starts `backup.service` when the database holds a vereniging or a Transit key version the last backup did not (`opencash-key-versions`) | none |
| `backup-check.timer` | `opencash-backup-check` every hour: fails when no backup finished in the last 26 hours, no restore test passed in the last 35 days, or the disk is fuller than 70% | none |
| `restore-test.timer` | `opencash-restore-test` on the first of every month at 04:00: restores the newest backup in the bucket into a throwaway PostgreSQL cluster here and a throwaway OpenBao on the OpenBao server, checks them, removes both | none |
| `key-deletion.timer` | `opencash vereniging:delete-departed` at 03:30, as its own user `opencash-keys` with the only OpenBao token that deletes a key (`/etc/opencash/key-deletion.env`): deletes each vereniging that left, its key first, at most three a day | none |
| `alert@.service` | mails `ALERT_TO` (`ops@opencash.nl`) when `backup`, `backup-new-key`, `backup-check`, `restore-test`, `key-deletion`, `clamav-daemon`, `clamav-freshclam`, `clamd-check` or an `opencash-*` unit fails | none |
| logrotate | rotates `/var/log/nginx/*.log` every day and deletes them after 14 days, nginx reopens them on USR1 | none |
| journald | keeps the logs of every service at most a year (`/etc/systemd/journald.conf.d/opencash.conf`), as the privacy statement says | none |
| `localhost-tls.timer` | renews PostgreSQL's localhost certificate | none |
| unattended-upgrades | installs security updates every day and reboots at 04:00 when one needs it | none |

The framework has no TLS listener (laravel-rust 0.4 `deployment.md`, "Behind
a load balancer"), so nginx terminates TLS, the app speaks plain HTTP to it on
the same host and `TRUSTED_PROXIES=127.0.0.1`. The app reaches PostgreSQL over
TLS, verified against a CA that exists only on this server, and OpenBao at
`https://10.0.0.3:8200`, verified against the OpenBao server's CA; both CAs sit
in the system trust store.

### The OpenBao server

| Part | How | Listens on |
|---|---|---|
| OpenBao 2.7.3 | the release's `.deb`, user `openbao`, raft storage, static seal, TLS 1.3 (`docs/operations/openbao.md`) | 10.0.0.3:8200, for `10.0.0.2` only |
| `openbao-watch.timer` | `opencash-bao-watch` every five minutes, as `openbao`: fails on unusual use in the OpenBao audit log (`docs/operations/openbao.md`) | none |
| `openbao-tls.timer` | renews OpenBao's certificate, for `10.0.0.3` and `127.0.0.1`, under the server's own CA | none |
| `opencash-bao-restore-test` | the OpenBao half of the app server's restore test, started over SSH as `restore-test` with a key that starts nothing else, only from `10.0.0.2`: restores the snapshot it is sent into a throwaway OpenBao and decrypts the canary | 127.0.0.1:8210 and 8211 during the run |
| logrotate | rotates `/var/log/openbao/audit.log` every day and keeps 90 days, OpenBao reopens the file on the reload's SIGHUP | none |
| `alert@.service` | mails `ALERT_TO` (`ops@opencash.nl`) when `openbao`, `openbao-watch` or `openbao-tls` fails | none |
| journald | as on the app server | none |
| unattended-upgrades | installs security updates every day and reboots at 05:00 when one needs it, after the night's backup, key deletion and restore test | none |

OpenBao's CA is made at first boot on the OpenBao server and its key never
leaves it. Because the app server trusts it, the CA carries name constraints
(RFC 5280 4.2.1.10): it signs only for `10.0.0.3`, `127.0.0.1` and
`openbao.invalid` (RFC 6761 6.4), so the OpenBao server cannot pose as another
host the app talks to.

The app server's backup and new-key check reach OpenBao with `curl`, TLS 1.3
and only the X25519MLKEM768 group, so no classical key exchange runs between
the servers (`docs/ARCHITECTURE.md` 4.2). The app uses rustls, which offers
X25519MLKEM768 first.

Ubuntu 26.04 is required for OpenSSL 3.5, which gives nginx, PostgreSQL and
curl the X25519MLKEM768 group; its archive carries PostgreSQL 18.7, nginx 1.28,
GnuPG 2.4, the AWS CLI 2.31 and Node.js 22.22 (both universe). Both first-boot
scripts stop on 24.04. The SSR bundle is one file tree without
`node_modules`, built in CI with the Node.js `docs/VERSIONS.md` pins. The
release binary is built on Ubuntu 24.04 against glibc 2.39 and runs on 26.04's
newer glibc.

Two programs come from their GitHub releases, pinned by sha256 in the
first-boot scripts and `docs/VERSIONS.md`: OpenBao 2.7.3
(`openbao_2.7.3_linux_arm64.deb`, its Sigstore signature checked against
OpenBao's release workflow before the hash was pinned) on the OpenBao server,
and the GitHub CLI 2.102.0 (its build attestation checked the same way) on the
app server, for the deploy's `gh attestation verify`, which Ubuntu's `gh` is
too old for.

## Backups

The design is in `docs/ARCHITECTURE.md` 4.11. Every night `opencash-backup`
on the app server writes a set: a `pg_dump` of the database, a raft snapshot
of OpenBao, `canary.txt` for the restore test and `files.list`, which names
the objects that hold the files of `/var/lib/opencash/storage/app/private`
(documents, kept bank files and other uploads, each sealed under its
vereniging's key). The files are listed after the dump, and a document's file
is written before its row commits, so every document the dump names is in the
list.

`opencash-backup-files` sends each file once (#1259), as its own object
`files/<path>/<modification time>-<size>.<set>`; `files.list` holds each
file's path, object and sha256. A file whose path, modification time and size
match the previous set's list keeps that object; any other goes up as a new
object, so no object is overwritten. After the set is up, the script removes
every object no set in the bucket lists. It refuses to run while a lifecycle
rule reaches anything but `opencash/`. `scripts/checks/backup-files.sh` runs
both scripts on a stub bucket in CI.

The snapshot comes from OpenBao over the private network with the backup
token (`GET sys/storage/raft/snapshot`); it holds the keys encrypted under the
unseal key, which no backup holds. GnuPG encrypts the dump, each file object
and the snapshot with AES-256 in OCB mode under a passphrase made at first
boot. Each object goes up in one PUT, which Hetzner takes up to 5 GB (Hetzner
Docs, Object Storage overview); a document is at most 40 MB. The set goes to:

- the bucket `opencash-backups` (private, no Object Lock) under
  `opencash/<time>/`, the only copy off the server, with the file objects
  under `files/`. The lifecycle rule (`backup-lifecycle.json`) removes a set
  after 35 days, and `opencash-backup-files` removes the objects no remaining
  set lists, so a deleted or redacted file stays restorable for 35 days.
  Nothing else deletes from the bucket.
- `/var/backups/opencash/<time>/` on the app server's disk, only the newest
  set, for a fast restore of the database and OpenBao. It holds no files.

Before the snapshot, the backup writes each vereniging with the Transit key
version of its data key (`opencash-key-versions`) into
`/var/lib/opencash-backup/key-versions`. The app makes a vereniging's Transit
key before it stores the vereniging, and `keys:rotate` adds a key version
before it rewraps the data key, so each line has its key in that snapshot.
`opencash-backup-new-key` starts `backup.service` when a line is new. The
`sign-in-lookup` key, made at the first sign-in, and the `signup-contacts`
key, made at the first signup, wait for the nightly run.
The backup token reaches no key names. The OpenBao server holds no bucket key
and no backup passphrase.

A failed step fails the script, and a failed unit mails `ALERT_TO`;
`backup-check` alerts as the table above says, from the first backup on.

Every month `restore-test.service` takes the newest backup from the bucket,
checks its `SHA256SUMS`, and restores the dump into a throwaway PostgreSQL
cluster listening only on a socket in a folder under `/var/tmp`, with
production's `opencash*` roles. Only the OpenBao server can unseal a snapshot,
so the test sends the decrypted snapshot, the canary's ciphertext, the backup
token and the canary document's wrapped data key over SSH to
`restore-test@10.0.0.3`, whose key runs only `opencash-bao-restore-test`. That
script restores the snapshot into a throwaway OpenBao on 127.0.0.1:8210,
unsealed by the server's static key, decrypts the canary and unwraps the data
key with the backup token, and answers both.

The canary document is the one document the test opens; it never decrypts a
vereniging's document or reads the app's token or a vereniging's key (owner,
2026-12-20). It lives in `restore-canary/` on the local disk, outside every
vereniging, sealed as a vereniging's document is: AES-256-GCM under its own
data key, wrapped by the Transit key `restore-canary-document`. The app makes
that key and one data key (`transit/datakey/plaintext`) and never unwraps it
again; only the backup token may. The scheduler makes the canary within the
hour when it is missing (`restore_canary::ensure`), and it goes into every
backup with the other files. Of the files, only the canary's two objects come
down. The test then checks that:

- the restored `migrations` are production's, or the start of them;
- `journal_entries`, `journal_lines` and `audit_records` hold no more rows
  than production, which never deletes them;
- every restored journal entry has its `line_count` lines and sums to zero;
- every restored document has its file in the set's `files.list`, and every
  object `files.list` names is in the bucket;
- the restored OpenBao decrypts `canary.txt` to its text, a fixed text the
  backup encrypted under the transit key `restore-canary` with the backup
  token, whose policy reaches no vereniging key;
- the canary document and its wrapped key are in `files.list` and match their
  sha256, and the document opens with its data key from the restored OpenBao
  (`/usr/local/lib/opencash/open-document.mjs`, AES-256-GCM with
  `restore-canary-document/original` as associated data). A missing canary
  fails the test. The data key passes only through pipes.

Both servers stop their throwaway and remove its folder on every exit, also
after a failed check. A failure mails `ALERT_TO` with the unit name only.

Hetzner's Backups and whole-server snapshots stay off for both servers: an
image of the app server holds the database and the bucket key, one of the
OpenBao server its storage and the unseal key.

Known limit (#367): Hetzner's S3 credentials cannot be limited to writing, so
someone with root on the app server can delete or overwrite the off-host
copy. Object Lock stays off because a stolen key could then lock large
uploads for a long time at the owner's cost.

## Disk sizing

Measured on 2026-12-20 with the opt-in test `sizing::one_busy_vereniging_year`
(`scripts/dev/with-scratch-services.sh <scratch> -- cargo test one_busy_vereniging_year
-- --ignored --nocapture`). It seeds one synthetic vereniging with a busy
boekjaar through the real models and routes, so the encryption, the blind
indexes and the audit chain are the real ones: 15,066 journal lines in 5,100
entries, 3,000 bank lines from 50 weekly camt.053 files, 300 declaraties, 560
relaties, 7,663 audit records and 1,000 documents (600 phone photos of 2.7 MB,
encoded again, and 400 invoice PDFs of one or two pages). One vereniging-year
takes:

| What | Size | Where |
|---|---|---|
| Database, `pg_total_relation_size` growth of every table | 9.3 MB | the app server's disk |
| `pg_dump --format=custom`, as the nightly backup takes it | 2.6 MB | the server's disk (last night only) and 35 nights in the backup bucket |
| Documents and kept bank files | 398 MB (382.4 MB with the 400 KB ceiling of #1166, 234.4 MB since #1210 draws a PDF's pages on view) | the app server's disk, and once in the backup bucket (#1259) |

Of the database, `journal_lines` takes 2.5 MB, `bank_lines` 1.9 MB,
`audit_records` 1.6 MB and `journal_entries` 1.4 MB. Of the files, the photos
take 230.4 MB, the PDF originals 2.3 MB and the bank files 1.6 MB. Real
supplier PDFs carry fonts and logos, so their originals weigh more than the
synthetic ones.

What fits, with 3 boekjaren per vereniging and with 8 (the 7 years of the
bewaarplicht plus one, `docs/ARCHITECTURE.md` 4.11):

- **The app server's 80 GB disk:** the 70% alert leaves 56 GB; with 6 GB kept
  for the system, the releases and the logs, 50 GB is left. Documents stay on
  this disk until OpenCash has customers (`docs/ARCHITECTURE.md` 4.10). One
  vereniging-year takes 234.4 MB of documents, 9.3 MB of database and 2.6 MB
  of last night's dump, 246.3 MB: about 203 vereniging-years, some 67
  verenigingen with 3 years and 25 with 8. The database alone, at 11.9 MB,
  would fit 4,200 vereniging-years.
- **The backup bucket**, and 1 TB of Object Storage once documents move
  there (#1167): each file once and 35 nightly dumps, 234.4 MB plus 35 times
  2.6 MB, 325.4 MB per vereniging-year. The included 1 TB fits about 3,070
  vereniging-years, about 1,020 verenigingen with 3 years and 380 with 8.

The storage
overview of the admin dashboard (#1165) and the 70% alert show when to move
them; the costs are in `docs/research/document-storage.md`.

## Deploying and going back

The release workflow starts Deploy for every new release, and the
environment `production` holds it until you approve it. To go back, or to
deploy again, run it by hand (Actions, Deploy, Run workflow) with a version.
On the server the deploy key can only start
`/usr/local/sbin/opencash-deploy`. It:

1. downloads `opencash-<version>-aarch64-unknown-linux-gnu.tar.gz` and
   `SHA256SUMS` from the release and checks the sha256;
2. checks the build provenance with `gh attestation verify`, signed by
   `.github/workflows/release.yml` for that tag, with the job's token, which
   expires with the job;
3. compares the release's `migrations.sha256`, the sha256 of each
   migration source, with `/opt/opencash/schema.sha256`, the record of the
   migrations the database ran. A migration that shipped in a release is
   never edited (`scripts/checks/released-migrations.sh` fails CI), and
   `migrate` would not see an edit under the same name. When a
   migration the database ran changed, when there is no record, or when
   `opencash migrate:status --database migrations` lists a migration as
   `ran, not registered` (the database ran one this release does not have),
   it counts, as the `postgres` superuser, whether `verenigingen`, `users`,
   `journal_entries`, `documents` or `signups` holds a row:
   - with a row, it refuses the release and the running version stays;
   - without one, it stops the SSR server, the web server, the queue worker
     and the Congressus worker and rebuilds the schema with
     `opencash migrate:fresh --force --database migrations`;
4. otherwise runs `opencash migrate --force --database migrations`. Both
   run as `opencash_owner` through `DB_MIGRATIONS_URL` in
   `/etc/opencash/migrate.env`, which only this step reads. It then records
   the release's `migrations.sha256` as `schema.sha256`;
5. points `/opt/opencash/current` at the release in one rename, restarts the
   SSR server, the web server and the queue worker, and waits for
   `/api/version`, asked with `Host: app.opencash.nl` as nginx forwards it;
6. switches back to the previous release when the new one does not answer.

The workflow then fetches `https://app.opencash.nl/api/version` from the
runner and fails unless it reads `{"version":"<version>"}`, and fails when
`https://opencash.nl/` lacks the server-rendered motto (`id="motto"`).

To go back, run the workflow with the earlier version, a published release
whose build provenance checks out. The server keeps the running release and
the two newest others in `/opt/opencash/releases/`; for one of them the script
still downloads and checks the release, and reuses the unpacked copy.
Migrations only go forward (laravel-rust 0.4 `migrations.md`), so step 3
refuses a release older than a migration the database ran when the database
holds data, and the running version stays. Going back across a migration
means restoring the last backup taken before it; bookings made since that
backup are lost, so first export or note them:

1. as root, follow [Restore](#restore), the database, with that backup's `<time>`, up to
   and including the rename to `opencash_replaced`; leave out the last three
   commands, because the running binary would migrate the backup forward
   again;
2. run Deploy with the earlier version: its own binary migrates the backup
   to that version, and the script restarts the SSR server, the web server
   and the queue worker;
3. as root, `systemctl start opencash-schedule.timer backup.timer`.

## Owner steps

These build both servers from nothing.

### Before the servers

1. Make the deploy key on your own machine and keep only the public half in
   the file:
   `ssh-keygen -t ed25519 -f opencash-deploy -N "" -C opencash-deploy`.
   Replace `ssh-ed25519 REPLACE-WITH-THE-DEPLOY-PUBLIC-KEY` in
   `cloud-init.yaml` with the contents of `opencash-deploy.pub`, keeping the
   `restrict,command=...` prefix, and `ssh-ed25519 REPLACE-WITH-THE-OWNER-PUBLIC-KEY`
   with your own public key, which signs in as `admin`. Root cannot sign in.
2. DNS for `opencash.nl`, before the first boot, so the certificate can be
   issued:
   - `A` and `AAAA` for `opencash.nl` to the app server's addresses;
   - `CNAME` for `www.opencash.nl` to `opencash.nl.` (it redirects to the apex);
   - `CNAME` for `app.opencash.nl` to `opencash.nl.` (the vereniging's app);
   - `CNAME` for `admin.opencash.nl` to `opencash.nl.` (the admin dashboard);
   - `CAA` for `opencash.nl`: `0 issue "letsencrypt.org"`.
3. The private network, with the CLI (hcloud 1.72), which needs an API token
   of the project (Console, Security, API tokens; delete it afterwards):

   ```sh
   hcloud network create --name opencash --ip-range 10.0.0.0/16 \
     --label project=opencash --label env=production --label owner=openhospi
   hcloud network add-subnet opencash --type cloud --network-zone eu-central --ip-range 10.0.0.0/24
   ```

In the Sentry organisation, under Legal & Compliance, check that the data
storage region is European Union (EU), that the Data Processing Amendment is
signed, and that "Use of aggregated identifying data" is off
(`docs/ARCHITECTURE.md` 4.13). Turn the AI features (Seer) off. Check these
again after every change to Sentry's terms.

### The app server

4. Rebuild the server with Ubuntu 26.04 and `cloud-init.yaml` as user data,
   attached to the network as `10.0.0.2`. A rebuild erases the disk. Use the
   CLI: a rebuild from the Console without user data runs the server's
   earlier user data again (Hetzner Cloud API, "Rebuild a Server from an
   Image", `user_data`, at most 32 KiB):

   ```sh
   hcloud image list --type system --architecture arm   # the name of Ubuntu 26.04
   hcloud server attach-to-network OpenCash --network opencash --ip 10.0.0.2
   hcloud server rebuild --image ubuntu-26.04 \
     --user-data-from-file deploy/hetzner/cloud-init.yaml OpenCash
   ```

5. In the Hetzner Console, leave Backups off and take no snapshots, for both
   servers. Add a Cloud Firewall to the app server that allows only TCP 22,
   80 and 443 in, as a second layer under `ufw`.
6. Sign in as `admin` and wait for the first boot:
   `cloud-init status --wait`, then read `/var/log/cloud-init-output.log`.
   Make two offline copies of `/etc/opencash/backup/passphrase`, in two
   places (`docs/operations/openbao.md`, "The unseal key"). Without the
   passphrase no backup can be read.

### The OpenBao server

7. Fill a copy of `openbao/cloud-init.yaml` with two public keys: your own
   for `admin` in place of `ssh-ed25519 REPLACE-WITH-THE-OWNER-PUBLIC-KEY owner`,
   and the app server's `/etc/opencash/backup/restore-test.key.pub`, which
   its first boot made, in place of
   `ssh-ed25519 REPLACE-WITH-THE-RESTORE-TEST-PUBLIC-KEY opencash-restore-test`,
   keeping the `restrict,from=...,command=...` prefix. Then create the
   server, attach it as `10.0.0.3` before it first boots, and start it:

   ```sh
   hcloud firewall create --name opencash-openbao --label project=opencash
   hcloud firewall add-rule opencash-openbao --direction in --protocol tcp --port 22 \
     --source-ips 0.0.0.0/0 --source-ips ::/0 --description "tcp 22"
   hcloud server create --name opencash-openbao --type cax11 --location fsn1 \
     --image ubuntu-26.04 --ssh-key opencash --firewall opencash-openbao \
     --label project=opencash --label role=openbao \
     --user-data-from-file <the filled copy> --start-after-create=false
   hcloud server attach-to-network opencash-openbao --network opencash --ip 10.0.0.3
   hcloud server poweron opencash-openbao
   ```

   `opencash-bao-first-boot` stops when the server has no `10.0.0.3`. A
   server that exists already gets the same user data with
   `hcloud server rebuild` after the attach, as in step 4.
8. Add the OpenBao server to your own `~/.ssh/config` as `opencash-openbao`,
   with its public IPv4 from the Hetzner Console and the same `User` and
   `IdentityFile` as the app server; every `ssh opencash-openbao` in this
   runbook and in `docs/operations/openbao.md` uses that name. Sign in as
   `admin`, wait for the first boot as in step 6, and check that
   `bao status` reads `Initialized false`.
9. Let the app server trust OpenBao's CA and know the OpenBao server's host
   key, comparing the fingerprints on both servers:

   ```sh
   # on the OpenBao server
   openssl x509 -noout -fingerprint -sha256 -in /usr/local/share/ca-certificates/opencash-openbao-ca.crt
   ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub
   # on the app server, with the CA's PEM text copied from the OpenBao server
   sudo tee /usr/local/share/ca-certificates/opencash-openbao-ca.crt && sudo update-ca-certificates
   sudo ssh-keyscan -t ed25519 10.0.0.3 | sudo tee /etc/opencash/backup/known_hosts
   sudo ssh-keygen -lf /etc/opencash/backup/known_hosts
   ```

10. Initialise OpenBao, in your own terminal:
    `ssh -t <the OpenBao server> sudo opencash-bao-init`. It enables
    Transit, writes the policies `opencash-app`, `opencash-admin`,
    `opencash-backup` and `opencash-key-delete` from `/etc/openbao/policies/`,
    makes the four
    periodic tokens into `/root/opencash-tokens.env` on the OpenBao server,
    revokes the root token, and shows the recovery key and the unseal key
    once. Keep both offline, each in your two places. A later root token
    comes from `sudo opencash-bao-root` on the OpenBao server, which makes
    one from the recovery key, runs a command or a shell with it and revokes
    it (`docs/operations/openbao.md`, "A new root token").

    Hand the tokens to the app server without showing them, then remove the
    file:

    ```sh
    ssh <the OpenBao server> sudo cat /root/opencash-tokens.env | ssh <the app server> sudo opencash-bao-tokens
    ssh <the OpenBao server> sudo shred -u /root/opencash-tokens.env
    ```

    `opencash-bao-tokens` puts the app's token in `OPENBAO_TOKEN` and the
    admin requests' token in `OPENBAO_ADMIN_TOKEN` of
    `/etc/opencash/app.env`, the backup's in `BAO_TOKEN` of
    `/etc/opencash/backup/backup.env` and the deletion's in
    `OPENBAO_DELETION_TOKEN` of `/etc/opencash/key-deletion.env`. A periodic
    token lives as long as it is renewed within its period: the app renews
    both its tokens every day from its scheduler, the key deletion and the backup
    at every run. A refused renewal fails `opencash-schedule`,
    `key-deletion` or `backup`, which mails `ALERT_TO`.

### HTTPS, the app and the backups

11. `sudo opencash-enable-https`: it accepts the Let's Encrypt subscriber
    agreement for `support@opencash.nl` (or the address you pass), gets the
    certificate for `opencash.nl`, `www.opencash.nl`, `app.opencash.nl` and
    `admin.opencash.nl`, turns on port 443 and checks that a client offering
    X25519MLKEM768 gets it.
12. Fill the empty values of `/etc/opencash/app.env` (mode 640, root and the
    `opencash` group):

    | Variable | Value |
    |---|---|
    | `OPENBAO_TOKEN`, `OPENBAO_ADMIN_TOKEN` | already set by `opencash-bao-tokens` in step 10 |
    | `ADMIN_GOOGLE_CLIENT_ID`, `ADMIN_GOOGLE_CLIENT_SECRET` | the OAuth client `OpenCash Admin (production)` of the Google Cloud project `opencash-admin`, with the redirect URI `https://admin.opencash.nl/auth/google/callback` (#418); empty, admin sign-in is off |
    | `SENTRY_DSN`, `OTEL_*` | Sentry project `opencash-server`, as `.env.example` describes |

    First boot already wrote the mail settings for the Google Workspace SMTP
    relay, which knows the server by its address, so there is no SMTP user or
    password:

    | Variable | Value |
    |---|---|
    | `MAIL_MAILER` | `smtp` |
    | `MAIL_HOST` | `smtp-relay.gmail.com` |
    | `MAIL_PORT` | `587`; the transport requires STARTTLS (RFC 3207) and refuses a relay without it |
    | `MAIL_FROM_ADDRESS` | `meldingen@opencash.nl`; the relay takes only addresses in `opencash.nl`, and the transport says `EHLO opencash.nl`, the domain of this address |
    | `MAIL_REPLY_TO_ADDRESS` | `support@opencash.nl` |

    It also wrote the stichting's details for the footer of the public site:

    | Variable | Value |
    |---|---|
    | `OPENCASH_LEGAL_NAME` | `Stichting OpenHospi` |
    | `OPENCASH_KVK` | `42025113` |
    | `OPENCASH_ADDRESS` | `Groningen` |
    | `OPENCASH_EMAIL` | `support@opencash.nl` |

    The relay's allow-list (Workspace Admin, Gmail, Routing, SMTP relay
    service) holds the app server's IPv4 address and its IPv6 /64, and
    the OpenBao server's IPv4 address for its alerts, with "Require TLS
    encryption" on. The app and `opencash-alert` connect over IPv4 only
    (`src/mail.rs`).

    First boot also made `APP_KEY`, `DATABASE_URL`, `DB_REKEY_URL`,
    `DB_ADMIN_URL` (the admin dashboard's own database user), `ADMIN_HOST`
    (`admin.opencash.nl`), `ADMIN_GOOGLE_HD` (`openhospi.nl`, the Workspace's
    primary domain), `ADMIN_GROUP_SUPPORT`, `ADMIN_GROUP_BESTUUR`,
    `ADMIN_NOTIFY_ADDRESS` (`ops@opencash.nl`, which gets a mail for every new
    signup; the app refuses to start without it), and `DB_MIGRATIONS_URL` in
    `/etc/opencash/migrate.env`; leave them. A server from before #722 lacks
    `ADMIN_NOTIFY_ADDRESS`: add `ADMIN_NOTIFY_ADDRESS=ops@opencash.nl` to
    `/etc/opencash/app.env` before the release that brings it.

    Admin sign-in asks, with the person's own token, whether they are a
    direct member of the bestuur group and then of the support group (Cloud
    Identity API `groups.lookup`, then `groups.memberships.lookup`). Set up:

    - the Cloud Identity API enabled in `opencash-admin`, the project of the
      OAuth client (Google Cloud console, APIs & Services, Library);
    - the scope `https://www.googleapis.com/auth/cloud-identity.groups.readonly`
      on the client's consent screen;
    - on both groups, Access settings, "Who can view members" on for Group
      Members: without it Google answers the membership lookup of a
      non-admin with 404, as if the account were no member;
    - each admin a direct member of their group; a member through a nested
      group is not found.

    A refused sign-in logs `admin sign-in: no groups` with Google's status,
    reason and message, e-mail addresses masked (#689), and the page says
    "Google kon je beheergroepen niet lezen": `403` `SERVICE_DISABLED` is the
    disabled API, `403` `ACCESS_TOKEN_SCOPE_INSUFFICIENT` the missing scope,
    `404` `NOT_FOUND` on the group lookup a wrong address in
    `ADMIN_GROUP_BESTUUR` or `ADMIN_GROUP_SUPPORT`. "Dit account heeft geen
    toegang tot het beheer" means the account is a direct member of neither
    group, or the groups hide their members.

13. The backups and the alerts:
    1. In the Hetzner Console, Security, S3 credentials, generate credentials
       named `opencash-backup`.
    2. On the app server, put them in `/etc/opencash/backup/backup.env`
       (mode 600, root), which holds the backup token of step 10:

       | Variable | Value |
       |---|---|
       | `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | the credentials of step 13.1 |
       | `BAO_TOKEN` | already set by `opencash-bao-tokens` in step 10 |
       | `BACKUP_BUCKET`, `AWS_ENDPOINT_URL`, `AWS_DEFAULT_REGION`, `BAO_ADDR` | already `opencash-backups`, `https://nbg1.your-objectstorage.com`, `nbg1` and `https://10.0.0.3:8200` |

    3. Apply the 35-day lifecycle rule to the bucket once, from the server
       (the file is in this directory; copy it to `/root/` first). It covers
       the sets under `opencash/` only; `opencash-backup` refuses to run
       while a rule reaches the file objects under `files/`:

       ```sh
       sudo bash -c 'set -a; . /etc/opencash/backup/backup.env; set +a
         aws s3api put-bucket-lifecycle-configuration --bucket opencash-backups \
           --lifecycle-configuration file:///root/backup-lifecycle.json
         aws s3api get-bucket-lifecycle-configuration --bucket opencash-backups'
       ```

    4. Limit the bucket to the app server. Hetzner Object Storage has no
       private network, so a bucket policy denies every request whose source
       address is not the server's public IPv4 or its IPv6 /64, whatever
       key it carries (Hetzner Docs, Object Storage FAQ, "Is it possible to
       change the visibility of existing Buckets?"). Copy
       `bucket-policy.json` to `/root/` and run on the server:

       ```sh
       sudo bash -c 'set -euo pipefail; set -a; . /etc/opencash/backup/backup.env; set +a
         ipv4="$(ip -4 -o addr show scope global | awk "{ split(\$4, a, \"/\"); print a[1]; exit }")"
         ipv6="$(ip -6 route show proto kernel | awk "\$1 ~ /\/64\$/ && \$1 !~ /^fe80/ { print \$1; exit }")"
         [[ -n $ipv4 && -n $ipv6 ]]
         sed -e "s|SERVER_IPV4_32|$ipv4/32|" -e "s|SERVER_IPV6_64|$ipv6|" /root/bucket-policy.json >/root/bucket-policy.server.json
         aws s3api put-bucket-policy --bucket opencash-backups --policy file:///root/bucket-policy.server.json
         aws s3api get-bucket-policy --bucket opencash-backups --query Policy --output text'
       ```

       Wait 15 minutes before the first backup; Hetzner applies a bucket
       change with that delay (the same FAQ). From then on the Hetzner
       Console can no longer list or show the bucket's objects; read them
       from the server with `aws s3 ls s3://opencash-backups/opencash/`.
       To change the addresses, run the step again from the new address;
       when no allowed host is left, the Console's "Reset visibility/policy"
       to Private removes the policy.
    5. `ALERT_TO` in `/etc/opencash/alert.env` on both servers is `ops@opencash.nl`, a
       Google Group of the team. The group's "Who can post" setting must let
       `meldingen@opencash.nl` post, or the relay's alerts bounce; send
       step 14's test mail to it too.
    6. Run `sudo systemctl start backup.service` once, read
       `journalctl -u backup.service`, and check that
       `aws s3 ls s3://opencash-backups/opencash/<time>/` on the server lists
       four objects. Then run `sudo systemctl start restore-test.service` and
       read `journalctl -u restore-test.service`.
14. Send one test mail through the relay from the server, over IPv4 with
    STARTTLS and `EHLO opencash.nl` (curl takes the EHLO name from the URL
    path), to an inbox you read:

    ```sh
    printf 'From: meldingen@opencash.nl\r\nTo: <you>\r\nSubject: OpenCash relay test\r\n\r\nTest.\r\n' >/tmp/relay-test.txt
    curl -4 --ssl-reqd --url smtp://smtp-relay.gmail.com:587/opencash.nl \
      --mail-from meldingen@opencash.nl --mail-rcpt <you> --upload-file /tmp/relay-test.txt
    ```

    In the received mail, "Show original" must read `SPF: PASS`,
    `DKIM: PASS` and `DMARC: PASS`.

### GitHub

15. Create the environment `production` (Settings, Environments) with you as
    required reviewer and deployment branches and tags limited to `main` and
    the tags `v*`.
16. Add two environment secrets to `production`:
    - `HETZNER_SSH_KEY`: the private half, `opencash-deploy`; then delete
      your local copy.
    - `HETZNER_KNOWN_HOSTS`: `ssh-keyscan -t ed25519 opencash.nl`, after you
      compared its fingerprint with `ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub`
      on the server.

    Set the repository variable `VITE_SENTRY_DSN` (Settings, Secrets and
    variables, Actions, Variables) to the DSN of the Sentry project
    `opencash-frontend`; the release workflow builds it into the browser
    assets of every release after it.
17. Approve the waiting Deploy run of the newest release, or run Deploy by
    hand with it when the release came before the server. The units start
    with the first deploy.
18. Once `https://opencash.nl/up` answers, set the repository variable
    `UPTIME_CHECK` to `on` (Settings, Secrets and variables, Actions,
    Variables). The Uptime workflow then fetches `/up` from GitHub every 15
    minutes; when it fails, it opens the issue "opencash.nl is down" with
    the label `deploy` unless it is open already, and closes it once `/up`
    answers again. GitHub mails the issue to whoever watches the repository.
    GitHub turns off a scheduled workflow after 60 days without repository
    activity, so the workflow enables itself again every Monday; when the
    Actions tab ever shows Uptime as disabled, enable it there.

## Secrets and where they live

Every file is on the app server unless the row names the OpenBao server.

| Secret | Made by | Where |
|---|---|---|
| PostgreSQL passwords of `opencash`, `opencash_rekey` and `opencash_admin` | first boot | `/etc/opencash/app.env` |
| Google OAuth client secret of the admin sign-in | step 12 | `app.env` |
| PostgreSQL password of `opencash_owner`, which owns the database | first boot | `/etc/opencash/migrate.env` (600, root) |
| `APP_KEY` | first boot | `/etc/opencash/app.env` |
| OpenBao unseal key | the OpenBao server's first boot | the OpenBao server's `/etc/openbao/unseal/unseal-1.key` (600, `openbao`), two offline copies from step 10; never in a backup |
| OpenBao recovery key and root token | step 10 | offline; the root token is revoked, a temporary one comes from `opencash-bao-root` on the OpenBao server |
| OpenBao app, backup and deletion tokens | step 10 | `app.env`, `backup.env`, `key-deletion.env` (600, root) |
| OpenBao's CA key and TLS key | the OpenBao server's first boot | the OpenBao server's `/etc/opencash/openbao-ca/ca.key` (600, root) and `/etc/openbao/tls/server.key` (600, `openbao`) |
| The restore test's SSH key | first boot | `/etc/opencash/backup/restore-test.key` (600, root); its public half in the OpenBao server's user data |
| Backup passphrase | first boot | `/etc/opencash/backup/passphrase` (600, root), two offline copies |
| S3 credentials `opencash-backup` | step 13 | `backup.env` |
| Sentry DSN | step 12 | `app.env` |
| Deploy key, known hosts | steps 1 and 16 | GitHub environment `production` |
| localhost CA key of PostgreSQL | first boot | `/etc/opencash/local-ca/ca.key` (600, root) |

## Changing a running server

Each server keeps the archive it booted from. `sudo tar -df
/var/lib/opencash-setup/files.tar.* -C /` lists every file that differs from
it (a server from before #1281 has `files.tar.gz`, a newer one
`files.tar.xz`; tar reads both). To bring a running server to a newer `root/`
or `openbao/root/`, decode that version's archive from its cloud-init file,
compare it the same way, install the changed files, and reload what reads
them (`systemctl daemon-reload`, nginx, OpenBao); a first-boot script never
runs twice.

### The nginx logs on a server from before it (#662, #682)

A server whose first boot predates #682 keeps no access log, or keeps
Ubuntu's combined one with query strings and Ubuntu's own rotation. Once, as
`admin`, from the new `root/` (`https.conf` is linked into
`/etc/nginx/opencash-https/`, so the new file applies by itself):

```sh
sudo install -m 644 /etc/opencash/nginx/http.conf /etc/nginx/sites-available/opencash
sudo install -m 644 /etc/logrotate.d/nginx /etc/logrotate.d/nginx
sudo nginx -t && sudo systemctl reload nginx
sudo nginx -T 2>/dev/null | grep -E '^\s*(log_format|access_log|error_log)'
sudo logrotate --debug /etc/logrotate.d/nginx
curl -s -o /dev/null 'https://opencash.nl/?check=1'; sudo tail -n 1 /var/log/nginx/access.log
```

`nginx -T` shows the `opencash` log format and an
`access_log /var/log/nginx/access.log opencash;` in each of the five servers,
which replaces Ubuntu's `access_log` of the http level (nginx,
`ngx_http_log_module`), and `error_log /var/log/nginx/error.log warn;`. The
last line of the access log shows `GET / HTTP/2.0` without `?check=1`, once.
`logrotate --debug` lists both logs with a daily rotation and 14 rotations
kept.

The error log keeps the full request line, query string included, when nginx
cannot reach the app (nginx has no format for error lines). That is accepted
(#682): a token lands there only while the app is down, the OIDC code is
single-use and expires in minutes, and only `root` and `adm` read the log.

### ClamAV on a server from before it (#1052)

A server whose first boot predates #1052 has no clamd, and the app refuses
every upload it keeps until one answers. Once, as `admin`, from the new
`root/`, before the first deploy of a release with the scan:

```sh
printf '%s\n' \
  'clamav-daemon clamav-daemon/LocalSocketGroup string opencash' \
  'clamav-daemon clamav-daemon/LocalSocketMode string 660' \
  'clamav-daemon clamav-daemon/StreamMaxLength string 40' | sudo debconf-set-selections
sudo apt-get install -y clamav-daemon clamav-freshclam clamdscan
grep -E '^(LocalSocketGroup|LocalSocketMode|StreamMaxLength) ' /etc/clamav/clamd.conf
r=~/root   # a copy of deploy/hetzner/root/ of the release
for unit in clamav-daemon clamav-freshclam; do
  sudo install -D -m 644 "$r/etc/systemd/system/$unit.service.d/opencash.conf" \
    "/etc/systemd/system/$unit.service.d/opencash.conf"
done
sudo install -m 644 "$r"/etc/systemd/system/clamd-check.{service,timer} /etc/systemd/system/
sudo install -m 755 "$r/usr/local/sbin/opencash-clamd-check" /usr/local/sbin/
sudo systemctl daemon-reload
sudo systemctl enable --now clamav-freshclam.service clamav-daemon.socket clamav-daemon.service clamd-check.timer
sudo /usr/local/sbin/opencash-clamd-check && echo clamd answers
systemctl show -p MemoryCurrent clamav-daemon.service
```

The `grep` shows `LocalSocketGroup opencash`, `LocalSocketMode 660` and
`StreamMaxLength 40M`. The last line gives clamd's memory with the signatures
loaded; record it in "What runs where". The peak while it reloads them is
about twice that (`ConcurrentDatabaseReload`, `clamd.conf(5)`).

### The admin dashboard on a server from before it (#366)

A server whose first boot predates the dashboard has `opencash_admin` without a
password and outside `pg_hba.conf`. Once, as `admin`:

1. Give the user a password: `p="$(openssl rand -hex 32)"`, then
   `sudo -u postgres psql -c "ALTER ROLE opencash_admin PASSWORD '$p'"`.
2. Install the new `pg_hba.conf` from `root/` and `sudo systemctl reload postgresql`.
3. Add to `/etc/opencash/app.env`: `DB_ADMIN_URL` (as `DB_REKEY_URL`, with the
   user `opencash_admin` and `$p`), `ADMIN_HOST=admin.opencash.nl`,
   `ADMIN_GOOGLE_HD=openhospi.nl`, the two group addresses and the OAuth client
   of step 12. The app refuses to start without `DB_ADMIN_URL` and `ADMIN_HOST`.

### The files in the backup on a server from before it (#1203, #1259, #1268)

A server whose backup predates #1203 backs up no documents. Once, as `admin`,
with `r` a copy of `deploy/hetzner/root/` and `o` of
`deploy/hetzner/openbao/root/` of the release, apply the lifecycle rule of
step 13.3 first (`backup-lifecycle.json` now covers `opencash/` only; Hetzner
takes a few minutes to apply it). Then, on the OpenBao server, install the
policies with the canary document's paths and write them with a root token,
which needs the recovery key (`docs/operations/openbao.md`, "A new root
token"). Deploy the release, so the scheduler makes the canary within the hour.
Then install the scripts and start a backup and the restore test by hand:

```sh
# On the OpenBao server, the owner:
sudo install -m 640 -o root -g openbao "$o"/etc/opencash/openbao/opencash-{app,backup}.hcl /etc/openbao/policies/
sudo opencash-bao-root sh -c 'bao policy write opencash-app /etc/openbao/policies/opencash-app.hcl &&
  bao policy write opencash-backup /etc/openbao/policies/opencash-backup.hcl'
sudo install -m 755 "$o/usr/local/sbin/opencash-bao-restore-test" /usr/local/sbin/
# On the app server, once /var/lib/opencash/storage/app/private/restore-canary/ holds original and key:
sudo install -m 755 "$r"/usr/local/sbin/opencash-{backup,backup-files,restore-test} /usr/local/sbin/
sudo install -D -m 644 "$r/usr/local/lib/opencash/open-document.mjs" /usr/local/lib/opencash/open-document.mjs
sudo install -m 644 "$r/etc/systemd/system/backup.service" /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl start backup.service && sudo systemctl start restore-test.service
journalctl -u backup.service -u restore-test.service -n 20 --no-pager
```

The backup's journal says how many files it sent and how many objects it
removed. The restore test's ends with `every restored document has its file in
the bucket` and `the canary document opens with its restored key`.

### The app's own host on a server from before it (#1243)

A server set up before #1243 serves the vereniging's app on `opencash.nl`.
A release with #1243 answers the app on `APP_URL`'s host only and refuses to
start without `SITE_URL`, so do this once, as `admin`, before its deploy,
with `r` a copy of `deploy/hetzner/root/` of the release (DNS already
resolves `app.opencash.nl`):

```sh
sudo install -m 644 "$r/etc/opencash/nginx/http.conf" /etc/opencash/nginx/http.conf
sudo install -m 644 "$r/etc/opencash/nginx/http.conf" /etc/nginx/sites-available/opencash
sudo install -m 644 "$r/etc/opencash/nginx/https.conf" /etc/opencash/nginx/https.conf
sudo install -m 755 "$r"/usr/local/sbin/opencash-{enable-https,deploy} /usr/local/sbin/
sudo nginx -t && sudo systemctl reload nginx
sudo opencash-enable-https
sudo sed -i 's|^APP_URL=.*|APP_URL=https://app.opencash.nl|' /etc/opencash/app.env
grep -q '^SITE_URL=' /etc/opencash/app.env || echo 'SITE_URL=https://opencash.nl' | sudo tee -a /etc/opencash/app.env
sudo grep -E '^(APP_URL|SITE_URL|ADMIN_HOST)=' /etc/opencash/app.env
```

`opencash-enable-https` adds `app.opencash.nl` to the certificate (certbot
expands it) and checks X25519MLKEM768 again. Then deploy the release; the
workflow requires its version at `https://app.opencash.nl/api/version`. The old
app paths on `opencash.nl` answer `404`, and sessions from before start over,
because the session cookie is now `__Host-` on the app's host.

Change the addresses registered at the providers to `app.opencash.nl`:

- Mollie Connect app: redirect URL `https://app.opencash.nl/integrations/mollie/callback`.
- Ponto Connect, the live product only, once Isabel approves it: redirect URI
  `https://app.opencash.nl/integrations/ponto/callback` and webhook
  `https://app.opencash.nl/api/webhooks/ponto` with the events
  `pontoConnect.account.detailsUpdated`, `account.reauthorized`,
  `account.transactionsCreated`, `account.transactionsUpdated`,
  `integration.accountAdded`, `integration.accountRevoked`,
  `integration.created`, `integration.revoked`, `organization.blocked` and
  `organization.unblocked` (not the pending, `paymentRequest` or
  synchronization events). The sandbox product never holds a production
  address and has no webhook, because Ponto needs https and the local app
  runs on http.
- A Congressus demo app that signs in to production: redirect URI
  `https://app.opencash.nl/sign-in/issuer/callback`.

## Restore

- **The bucket answers only the old server** (step 13.4). On a new
  host, first reset the policy: Hetzner Console, Object Storage, the
  bucket's menu, "Reset visibility/policy", Private. Wait 15 minutes, restore,
  then run step 13.4 on the new host.
- **The database:** as root, with `<time>` the backup to restore. The dump
  goes into a new, empty database, which then takes the live one's name; the
  live one stays as `opencash_replaced` until the app works again:

  ```sh
  set -a; . /etc/opencash/backup/backup.env; set +a
  mkdir -p /root/restore && cd /root/restore
  aws s3 cp --recursive "s3://opencash-backups/opencash/<time>/" .
  sha256sum -c SHA256SUMS
  systemctl stop opencash-web opencash-queue opencash-congressus opencash-schedule.timer opencash-schedule backup.timer
  runuser -u postgres -- psql -X -q -v ON_ERROR_STOP=1 <<'SQL'
  CREATE DATABASE opencash_restored OWNER opencash_owner;
  REVOKE ALL ON DATABASE opencash_restored FROM PUBLIC;
  GRANT CONNECT ON DATABASE opencash_restored TO opencash, opencash_admin, opencash_rekey;
  SQL
  gpg --batch --pinentry-mode loopback --passphrase-file /etc/opencash/backup/passphrase \
    --decrypt opencash.dump.gpg |
    runuser -u postgres -- pg_restore --exit-on-error --single-transaction -d opencash_restored
  runuser -u postgres -- psql -X -q -v ON_ERROR_STOP=1 <<'SQL'
  SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = 'opencash';
  ALTER DATABASE opencash RENAME TO opencash_replaced;
  ALTER DATABASE opencash_restored RENAME TO opencash;
  SQL
  cd /opt/opencash/current
  systemd-run --quiet --wait --pipe --collect --uid=opencash --gid=opencash \
    -p EnvironmentFile=/etc/opencash/app.env -p EnvironmentFile=/etc/opencash/migrate.env \
    -p WorkingDirectory="$PWD" "$PWD/opencash" migrate --force --database migrations
  systemctl start opencash-web opencash-queue opencash-congressus opencash-schedule.timer backup.timer
  ```

  A failed `pg_restore` leaves no half-restored database behind and the live
  one untouched: remove `opencash_restored` and start the services again. The
  migrate step brings a backup taken before the running version's migrations
  up to that version, as `opencash-deploy` does. Never restore with
  `pg_restore --clean` into the live database: it keeps every table a later
  migration made, so the next migration fails. When the app works, remove the
  old database with `runuser -u postgres -- dropdb opencash_replaced`. When
  the server itself survived, take the files from
  `/var/backups/opencash/<time>/` instead of the bucket.
- **The files:** as root, with `<time>` the same backup as the database, while
  the services are stopped as above. `opencash-restore-files` (in this
  directory; copy it to `/root/` first) fetches each object the set's
  `files.list` names, checks its sha256 and decrypts it into a new folder,
  which then replaces the whole local disk; the files it lacks (uploaded after
  the backup) go with it, as their rows went with the database:

  ```sh
  set -a; . /etc/opencash/backup/backup.env; set +a
  bash /root/opencash-restore-files <time> /var/lib/opencash/storage/app/private.restored
  chown -R opencash:opencash /var/lib/opencash/storage/app/private.restored
  mv -T /var/lib/opencash/storage/app/private /var/lib/opencash/storage/app/private.replaced
  mv -T /var/lib/opencash/storage/app/private.restored /var/lib/opencash/storage/app/private
  ```

  When the app works, remove `private.replaced`.
- **OpenBao:** the restore runbook of `docs/operations/openbao.md`, with
  `openbao.snap.gpg` of the same `<time>`, decrypted on the app server as
  above and copied to the OpenBao server, and an offline copy of the unseal
  key. The OpenBao server holds no backup passphrase.
- **The whole app server:** steps 4 to 6 with the old deploy key, then step
  9 and the public half of its new restore-test key in the OpenBao server's
  `/home/restore-test/.ssh/authorized_keys`, keeping the `restrict` prefix;
  then the database restore above, the old `app.env` values (`APP_KEY` from
  your notes, the OpenBao tokens from the old file or new ones made with
  `opencash-bao-root`, new database passwords are fine), and a deploy of the
  running version.
- **The whole OpenBao server:** steps 7 to 9 with the unseal key of the
  offline copies in place of the new one before OpenBao first starts, then
  the OpenBao restore runbook. The snapshot brings the tokens back, so the
  app server keeps its own.

## Not tested

**In CI:** `scripts/checks/cloud-init.sh` checks that both files parse, stay
within 28 KiB, that each archive holds its tree byte for byte under the sha256
its `runcmd` checks, and that every script passes shellcheck; `cloud-init
schema` of the Ubuntu 26.04 archive, in a container pinned by digest, checks
both packed files. `scripts/checks/openbao-watch.sh` runs the watch on
synthetic audit lines, a rotation included. `scripts/checks/deploy.sh` runs
`opencash-deploy` on synthetic releases with stubbed downloads, gh and units:
a first and a newer deploy, a refused return past a migration, a return to a
release with the same migrations, a release that does not answer, a sha256
mismatch, an edited migration refused with data and rebuilt on an empty
database, a return past a migration rebuilt on an empty database, and a server
without `schema.sha256` refused with data; `tests/it/database.rs` pins the
`migrate:status` line the refusal reads. `tests/it/backup.rs` runs
`open-document.mjs` on a document the app sealed, with the data key Transit
unwraps, and checks that another vereniging's key, another row, another file
and a changed byte fail. `scripts/checks/backup-files.sh` runs
`opencash-backup-files` and `opencash-restore-files` against a stub `aws` that
keeps the bucket in a folder.

**In an Ubuntu 26.04 Arm64 container, 2026-12-17** (one server then, with
`systemctl` and `ufw` stubbed):

- `opencash-first-boot` from start to end with the real OpenBao and gh
  packages; `sshd -t`, `visudo -c` and `systemd-analyze verify` on the
  written files;
- PostgreSQL: X25519MLKEM768 for a client offering it, the certificate
  verified for `localhost`, TLS 1.2 refused, `DATABASE_URL` signed in over TLS;
- OpenBao: X25519MLKEM768 on 127.0.0.1:8200, TLS 1.2 refused, the owner
  steps of step 10, a raft snapshot with the backup token, the audit log;
- nginx with a self-signed certificate in the Let's Encrypt path:
  X25519MLKEM768 negotiated, X25519 still served, TLS 1.2 refused, an unknown
  name refused, `www` and port 80 redirected to the apex, the ACME path served;
- `opencash-deploy` through `sudo` as `deploy` with stubs: a deploy, a newer
  deploy, a failed start that went back, an earlier version, and refusals of a
  wrong token, a sha256 mismatch, a missing release, an injected command and a
  missing token;
- `opencash-backup` with a stub `aws` that checked each Content-MD5: three
  objects per run, AES-256 OCB packets, the dump read by `pg_restore`;
  `opencash-alert` building its mail for a stub `curl`;
- `opencash-backup-check` on macOS bash against an empty folder, a fresh run
  and one older than 26 hours (fails, passes, fails);
- `opencash-backup` with the canary and `opencash-restore-test` against
  PostgreSQL 18, the OpenBao 2.7.3 package and a stub `aws`: a passing restore
  of a seeded schema that left no folder, process or audit line behind, and
  refusals of a set that failed its `SHA256SUMS` and of a canary that
  decrypted to other text, each cleaned up; `backup-check` failing on a
  restore stamp 40 days old;
- the database restore of "Restore" with PostgreSQL 18, on a synthetic
  database whose live copy had a migration and a table more than the backup,
  while a client held a lock: the restored database matched the backup in its
  migrations, rows, grants, row-level security, policies, triggers and
  functions, and kept the `CONNECT` grants; a truncated dump failed and left
  the live database as it was. The bucket download and the `systemctl` and
  `systemd-run` lines did not run.

**On macOS, 2026-12-19,** against OpenBao 2.7.3 with raft storage, a static
seal and a certificate under a name-constrained CA made as `opencash-bao-tls`
makes it:

- `bao operator init -format=json` answers `recovery_keys_b64`;
- the backup token renews itself, encrypts the canary, takes the snapshot over
  the HTTP API, and gets 403 on a `sys/` list and on a vereniging key;
- `opencash-bao-restore-test` (macOS tar, no `setpriv`) restored the snapshot
  and decrypted the canary; a wrong token and a stdin that is no tar failed;
  no folder or process stayed behind;
- the move as `opencash-bao-migrate` does it (a second instance with the first
  one's static key, a throwaway init, `raft snapshot restore -force`) left it
  unsealed; the old app token renewed, decrypted its old ciphertext and made a
  new key; both root tokens were gone; a restart unsealed it again;
- OpenSSL 4.1 negotiated X25519MLKEM768 with TLS 1.3; OpenSSL 4.1 and
  rustls-webpki 0.103.17 accepted the certificate for `10.0.0.3` and
  `127.0.0.1` and refused one for `example.com` or `10.0.0.2` under that CA;
- `opencash-bao-tokens` set the three tokens in synthetic files and refused an
  unknown name, a value that is no token and a partial set.

**On production, 2026-12-17:** the deploy of v0.1.0 through the Deploy
workflow, with `gh attestation verify` accepting the release's build
provenance, and an OpenBao restore from a backup.

**On production, 2026-12-20, the move of OpenBao to its own server (#367):**
the OpenBao server's cloud-init rebuild, with `openbao`,
`openbao-watch.timer`, `openbao-tls.timer` and unattended-upgrades active; the
private network, with `ufw` letting only `10.0.0.2` reach port 8200 and 8200
closed from the internet; a TLS 1.3 handshake from the app server to OpenBao
on X25519MLKEM768 with the certificate verified; `opencash-bao-migrate`; a
relay alert mail; `opencash-backup` storing sets in Hetzner Object Storage;
`opencash-backup-new-key` running clean; and `opencash-restore-test` over SSH
between the servers. ClamAV was installed on the app server the same day
(#1052).

**On production, 2026-12-21, the deploy of v0.2.0:** "The app's own host on a
server from before it", with `opencash-enable-https` expanding the Let's
Encrypt certificate to `app.opencash.nl` (certbot `--expand`, #1314) and the
X25519MLKEM768 check passing; the lifecycle rule on `opencash/`; the policies
with the canary document's paths, written with a root token; and a backup
followed by `opencash-restore-test`, whose files check passed and whose canary
document opened with its restored key.

**Not run anywhere:** `opencash-first-boot` in a real cloud-init boot on
Hetzner, `opencash-bao-init` on a server, the audit log's rotation with
OpenBao reopening it, the sandboxing of the units,
`opencash-clamd-check` and the debconf answers in a first boot, and
the Uptime workflow against the live site. A rebuild drill of the OpenBao
server on Hetzner is #1242, on hold.
