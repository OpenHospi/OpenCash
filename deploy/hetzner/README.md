<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# OpenCash on one Hetzner server

One Arm64 server in Falkenstein (FSN1) runs everything until #367 moves OpenBao
to its own server (owner, 2026-12-17): the app, its queue worker, scheduler and SSR server,
PostgreSQL 18 and OpenBao. `cloud-init.yaml` builds it from a fresh Ubuntu 26.04 LTS image;
`.github/workflows/deploy.yml` puts a release on it. Every file the server
gets is in `root/`, under its path on the server (`root/etc/...` is
`/etc/...`). `scripts/checks/cloud-init.sh --write` packs `root/` into
`files.tar.gz` inside `cloud-init.yaml`, and the first boot checks its sha256,
unpacks it over `/` and runs `opencash-first-boot`. The file stays well under
the 32 KiB of user data Hetzner takes; the check holds it within 28 KiB. Backups go to a copy on
the server and to the bucket `opencash-backups` in Object Storage in
Nuremberg (NBG1).

## What runs where

| Part | How | Listens on |
|---|---|---|
| nginx | Ubuntu package; serves `opencash.nl` and `admin.opencash.nl` to the app and redirects `www` to the apex; terminates TLS 1.3 with X25519MLKEM768 first, X25519 and P-256 as fallback; a Let's Encrypt ECDSA certificate; an access log with the fields of the combined format but no query string, and an error log of level `warn`, both deleted after 14 days (#662, #682) | 80, 443 |
| `opencash-web.service` | the release binary, user `opencash` | 127.0.0.1:8000 |
| `opencash-queue.service` | `opencash queue:work` | none |
| `opencash-congressus.service` | `opencash queue:work --queue=congressus`: one Congressus job at a time, so the requests of all verenigingen stay paced | none |
| `opencash-ssr.service` | `node bootstrap/ssr/app.js` of the release, Ubuntu's `nodejs`: renders the first page of a visit for the app (`INERTIA_SSR=true`); without it the app renders on the client | 127.0.0.1:13714 |
| `opencash-schedule.timer` | `opencash schedule:run` every minute | none |
| PostgreSQL 18 | Ubuntu package; TLS 1.3 only, X25519MLKEM768 first, scram-sha-256, `hostssl` only | localhost:5432 |
| OpenBao 2.7.3 | the release's `.deb`, user `openbao`, raft storage, static seal (`docs/operations/openbao.md`) | 127.0.0.1:8200 |
| `backup.timer` | `opencash-backup` at 02:30 | none |
| `backup-check.timer` | `opencash-backup-check` every hour: fails when no backup finished in the last 26 hours or no restore test passed in the last 35 days | none |
| `restore-test.timer` | `opencash-restore-test` on the first of every month at 04:00: restores the newest backup in the bucket into a throwaway PostgreSQL cluster and a throwaway OpenBao, checks them, removes both | 127.0.0.1:8210 and 8211 during the run |
| `key-deletion.timer` | `opencash vereniging:delete-departed` at 03:30, as its own user `opencash-keys` with the only OpenBao token that deletes a key (`/etc/opencash/key-deletion.env`): deletes each vereniging that left, its key first, at most three a day | none |
| `openbao-watch.timer` | `opencash-bao-watch` every five minutes, as `openbao`: fails on unusual use in the OpenBao audit log (`docs/operations/openbao.md`) and marks a new vereniging key or the sign-in-lookup key | none |
| `openbao-snapshot.path` | starts `backup.service` when the watch marked a new key | none |
| logrotate | rotates `/var/log/openbao/audit.log` every day and keeps 90 days, OpenBao reopens the file on the reload's SIGHUP; rotates `/var/log/nginx/*.log` every day and deletes them after 14 days, nginx reopens them on USR1 | none |
| `alert@.service` | mails `ALERT_TO` (`ops@opencash.nl`) when `backup`, `backup-check`, `restore-test`, `key-deletion`, `openbao`, `openbao-watch` or an `opencash-*` unit fails | none |
| journald | keeps the logs of every service at most a year (`/etc/systemd/journald.conf.d/opencash.conf`), as the privacy statement says | none |
| `localhost-tls.timer` | renews the localhost certificates of PostgreSQL and OpenBao | none |

The app speaks plain HTTP only to nginx on the same host; the framework has no
TLS listener (laravel-rust 0.4 `deployment.md`, "Behind a load balancer"), so
nginx terminates TLS and `TRUSTED_PROXIES=127.0.0.1`. The app reaches
PostgreSQL and OpenBao over TLS with the certificate verified against a CA
that exists only on this server and sits in the system trust store.

Ubuntu 26.04 is required: its OpenSSL 3.5 gives nginx and PostgreSQL the
X25519MLKEM768 group, and its own archive carries PostgreSQL 18.7, nginx
1.28, GnuPG 2.4, the AWS CLI 2.31 and Node.js 22.22 (both universe), so no
third-party apt repository is needed. The SSR bundle is one self-contained
file tree with no `node_modules`; CI builds it with the Node.js that
`docs/VERSIONS.md` pins, and the server runs it on Ubuntu's Node.js 22. On 24.04 (OpenSSL 3.0) neither nginx nor PostgreSQL
could offer the hybrid group, so `opencash-first-boot` stops there.

Two programs come from their GitHub releases, pinned by sha256 in
`cloud-init.yaml` and `docs/VERSIONS.md`: OpenBao 2.7.3
(`openbao_2.7.3_linux_arm64.deb`, whose Sigstore signature was checked
against the identity of OpenBao's release workflow before the hash was
pinned) and the GitHub CLI 2.102.0 (its build attestation checked the same
way), which the deploy script needs for `gh attestation verify`; Ubuntu's
own `gh` is too old for that command.

The release binary is built on an Ubuntu 24.04 runner against glibc 2.39.
glibc keeps old symbol versions, so it runs on 26.04's newer glibc.

## Backups

Every night `opencash-backup` writes a `pg_dump` of the database and a raft
snapshot of OpenBao, and `canary.txt` for the restore test. The snapshot
holds no unseal key: it holds the keys encrypted under it. GnuPG encrypts
the dump and the snapshot with AES-256 in OCB mode, an authenticated mode,
under a passphrase made at first boot. The files go to:

- the bucket `opencash-backups` (private, no Object Lock) under
  `opencash/<time>/`, the only copy off the server. The bucket's lifecycle
  rule (`backup-lifecycle.json`) removes each object after 35 days, as the
  verwerkersovereenkomst promises. The script never deletes from the bucket.
- `/var/backups/opencash/<time>/` on the server's own disk, for a fast
  restore, kept 7 days.

The script fails when a step fails or when the disk is fuller than 80% after
the run, and a failed `backup.service` mails `ALERT_TO`. Every hour
`backup-check.service` fails, and so mails `ALERT_TO`, when no backup
finished in the last 26 hours; it starts with the first backup.

Every month `restore-test.service` proves a backup can be restored. It
takes the newest backup from the bucket, checks its `SHA256SUMS`, and
restores the dump into a throwaway PostgreSQL cluster that listens only on a
socket in a folder under `/var/tmp`, with production's `opencash*` roles.
The snapshot goes into a throwaway OpenBao on 127.0.0.1:8210, unsealed by
the same static key. It then checks that:

- the restored `migrations` are production's, or the start of them;
- `journal_entries`, `journal_lines` and `audit_records` hold no more rows
  than production, which never deletes them;
- every restored journal entry has its `line_count` lines and sums to zero;
- the restored OpenBao decrypts `canary.txt`, a fixed text the backup
  encrypted under the transit key `restore-canary` with the backup token,
  whose policy reaches no vereniging key.

It stops both and removes the folder on every exit, also after a failed
check. A failure mails `ALERT_TO` with the unit name only, and
`backup-check` fails when no run passed in 35 days, so a run that never
starts alerts too.

Hetzner's Backups and snapshots of the whole server stay off, because such
an image holds the database, the OpenBao storage and the unseal key together.

Known limit until OpenBao and the backups move off this server (#367):
Hetzner's S3 credentials cannot be limited to writing, so the key on this
server can also delete or overwrite the backups in the bucket. Someone with
root on the server can therefore remove the off-host copy. Object Lock is
left off because a stolen key could then lock large uploads for a long time
at the owner's cost; it comes with the separate backup server of #367.

## Disk sizing

Measured on 2026-12-20 with the opt-in test `sizing::one_busy_vereniging_year`
(`scripts/dev/with-scratch-services.sh <scratch> -- cargo test one_busy_vereniging_year
-- --ignored --nocapture`). It seeds one synthetic vereniging with a busy boekjaar through
the real models and routes, so the encryption, the blind indexes and the audit chain are
the real ones: 15,066 journal lines in 5,100 entries, 3,000 bank lines from 50 weekly
camt.053 files, 300 declaraties, 560 relaties, 7,663 audit records and 1,000 documents
(600 phone photos of 2.7 MB, encoded again, and 400 invoice PDFs of one or two pages). One
vereniging-year takes:

| What | Size | Where |
|---|---|---|
| Database, `pg_total_relation_size` growth of every table | 9.3 MB | the app server's disk |
| `pg_dump --format=custom`, as the nightly backup takes it | 2.6 MB | the server's disk (last night only) and 35 nights in the backup bucket |
| Documents and kept bank files | 398 MB | Object Storage |

Of the database, `journal_lines` takes 2.5 MB, `bank_lines` 1.9 MB, `audit_records`
1.6 MB and `journal_entries` 1.4 MB. Of the documents, the kept pages take 394 MB (the
photos and the drawn PDF pages), the PDF originals 2.3 MB and the bank files 1.6 MB. Real
supplier PDFs carry fonts and logos, so their originals weigh more than the synthetic ones.

What fits, with 3 boekjaren per vereniging and with 8 (the 7 years of the bewaarplicht
plus one, `docs/ARCHITECTURE.md` 4.11):

- **The app server's 80 GB disk:** the 70% alert leaves 56 GB; with 6 GB kept for the
  system, the releases and the logs, 50 GB holds the database plus last night's dump at
  11.9 MB per vereniging-year: 4,200 vereniging-years, so about 1,400 verenigingen with
  3 years and 525 with 8.
- **1 TB of Object Storage:** 398 MB of documents plus 35 nightly dumps of 2.6 MB, 489 MB
  per vereniging-year: 2,045 vereniging-years, so about 680 verenigingen with 3 years and
  255 with 8.

The documents fill the bucket long before the database fills the disk.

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
3. refuses the release when `opencash migrate:status --database migrations`
   lists a migration as `ran, not registered`: the database ran a migration
   this release does not have, so it is older than the schema;
4. runs `opencash migrate --force --database migrations`, as
   `opencash_owner` through `DB_MIGRATIONS_URL` in `/etc/opencash/migrate.env`,
   which only this step reads;
5. points `/opt/opencash/current` at the release in one rename, restarts the
   SSR server, the web server and the queue worker, and waits for
   `/api/version`, asked with `Host: opencash.nl` as nginx forwards it;
6. switches back to the previous release when the new one does not answer.

The workflow then fetches `https://opencash.nl/api/version` from the runner
and fails unless it reads `{"version":"<version>"}`, and fails when
`https://opencash.nl/` lacks the server-rendered motto (`id="motto"`).

To go back, run the workflow with the earlier version, a published release
whose build provenance checks out, as for any deploy. The server keeps the
running release and the two newest others in `/opt/opencash/releases/`; for
one of them the script still downloads and checks the release, and reuses the
unpacked copy. Migrations only go
forward (laravel-rust 0.4 `migrations.md`), so step 3 refuses a release older
than a migration the database ran and the running version stays. Going back
across a migration means restoring the last backup taken before it; bookings
made since that backup are lost, so first export or note them:

1. as root, follow [Restore](#restore), the database, with that backup's `<time>`, up to
   and including the rename to `opencash_replaced`; leave out the last three
   commands, because the running binary would migrate the backup forward
   again;
2. run Deploy with the earlier version: its own binary migrates the backup
   to that version, and the script restarts the SSR server, the web server
   and the queue worker;
3. as root, `systemctl start opencash-schedule.timer backup.timer`.

## Owner steps

### Before the server

1. Make the deploy key on your own machine and keep only the public half in
   the file:
   `ssh-keygen -t ed25519 -f opencash-deploy -N "" -C opencash-deploy`.
   Replace `ssh-ed25519 REPLACE-WITH-THE-DEPLOY-PUBLIC-KEY` in
   `cloud-init.yaml` with the contents of `opencash-deploy.pub`, keeping the
   `restrict,command=...` prefix, and `ssh-ed25519 REPLACE-WITH-THE-OWNER-PUBLIC-KEY`
   with your own public key, which signs in as `admin`. Root cannot sign in.
2. DNS for `opencash.nl`, before the first boot, so the certificate can be
   issued:
   - `A` and `AAAA` for `opencash.nl` to the server's addresses;
   - `CNAME` for `www.opencash.nl` to `opencash.nl.` (it redirects to the apex);
   - `CNAME` for `admin.opencash.nl` to `opencash.nl.` (the admin dashboard,
     served by the same app);
   - `CAA` for `opencash.nl`: `0 issue "letsencrypt.org"`.

In the Sentry organisation, under Legal & Compliance, check that the data
storage region is European Union (EU), that the Data Processing Amendment
is signed, and that "Use of aggregated identifying data" is off, so Sentry
does not use error messages, stack traces or spans for its own product work
(`docs/ARCHITECTURE.md` 4.13). Turn the AI features (Seer) off. Check these
again after every change to Sentry's terms.

### The server

3. Rebuild the server with Ubuntu 26.04 and this file as user data. A
   rebuild erases the disk. The Hetzner Cloud API takes user data on a
   rebuild: "Rebuild a Server from an Image" has a `user_data` field, at most
   32 KiB, and "If not specified, the Server's previous user_data value will
   be re-used" (Hetzner Cloud API reference, checked 2026-12-17). A rebuild
   from the Console without user data therefore runs the user data of the
   server's earlier life again. Rebuild with the CLI instead, which passes
   the file (`hcloud server rebuild`, `--user-data-from-file`, hcloud 1.72):

   ```sh
   hcloud image list --type system --architecture arm   # the name of Ubuntu 26.04
   hcloud server rebuild --image ubuntu-26.04 \
     --user-data-from-file deploy/hetzner/cloud-init.yaml <server name>
   ```

   The CLI needs an API token of the project (Console, Security, API
   tokens); delete the token afterwards.
4. In the Hetzner Console, leave Backups off and take no snapshots. Add a
   Cloud Firewall that allows only TCP 22, 80 and 443 in, as a second layer
   under `ufw`.
5. Sign in as `admin` and wait for the first boot:
   `cloud-init status --wait`, then read `/var/log/cloud-init-output.log`.
6. Make two offline copies of `/etc/openbao/unseal/unseal-1.key` and of
   `/etc/opencash/backup/passphrase`, in two places
   (`docs/operations/openbao.md`, "The unseal key"). Without the passphrase
   no backup can be read.

### OpenBao

7. As `admin`, with `BAO_ADDR` and `BAO_CACERT` from `/etc/profile.d/openbao.sh`:

   ```sh
   bao operator init -recovery-shares=1 -recovery-threshold=1
   export BAO_TOKEN=<the root token>
   bao secrets enable transit
   bao policy write opencash-app /etc/openbao/policies/opencash-app.hcl
   bao policy write opencash-backup /etc/openbao/policies/opencash-backup.hcl
   bao policy write opencash-key-delete /etc/openbao/policies/opencash-key-delete.hcl
   bao token create -policy=opencash-app -no-default-policy -orphan -period=768h
   bao token create -policy=opencash-backup -no-default-policy -orphan -period=768h
   bao token create -policy=opencash-key-delete -no-default-policy -orphan -period=768h
   bao token revoke -self
   ```

   Keep the recovery key offline with the unseal key. A later root token
   comes from `sudo opencash-bao-root`, which makes one from the recovery key,
   runs a command or a shell with it and revokes it
   (`docs/operations/openbao.md`, "A new root token").

   Put the first token in
   `OPENBAO_TOKEN` of `/etc/opencash/app.env`, the second in `BAO_TOKEN`
   of `/etc/opencash/backup/backup.env` and the third in
   `OPENBAO_DELETION_TOKEN` of `/etc/opencash/key-deletion.env`. A periodic
   token lives as long as it is renewed within its period: the app renews its
   token every day from its scheduler, the key deletion and the backup at every
   run. A refused renewal fails `opencash-schedule`, `key-deletion` or
   `backup`, which mails `ALERT_TO`.

### HTTPS, the app and the backups

8. `sudo opencash-enable-https`: it accepts the Let's Encrypt subscriber
   agreement for `support@opencash.nl` (or the address you pass), gets the certificate for
   `opencash.nl`, `www.opencash.nl` and `admin.opencash.nl`, turns on port 443 and checks that a
   client offering X25519MLKEM768 gets it.
9. Fill the empty values of `/etc/opencash/app.env` (mode 640, root and the
   `opencash` group):

   | Variable | Value |
   |---|---|
   | `OPENBAO_TOKEN` | the app token of step 7 |
   | `ADMIN_GOOGLE_CLIENT_ID`, `ADMIN_GOOGLE_CLIENT_SECRET` | the OAuth client `OpenCash Admin (production)` of the Google Cloud project `opencash-admin`, with the redirect URI `https://admin.opencash.nl/auth/google/callback` (#418); empty, admin sign-in is off |
   | `SENTRY_DSN`, `OTEL_*` | Sentry project `opencash-server`, as `.env.example` describes |
   | `FILESYSTEM_DISK`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_DEFAULT_REGION`, `AWS_BUCKET`, `AWS_ENDPOINT` | the Object Storage bucket for documents |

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
   service) must hold the server's IPv4 address and its IPv6 /64, with
   "Require TLS encryption" on. The app connects over IPv4 only (`src/mail.rs`),
   so the IPv4 entry is the one in use. `APP_KEY`, `DATABASE_URL` and
   `DB_REKEY_URL` were made at first boot, with `DB_ADMIN_URL` for the admin
   dashboard's own database user and the dashboard's settings `ADMIN_HOST`
   (`admin.opencash.nl`), `ADMIN_GOOGLE_HD` (`openhospi.nl`, the Workspace's
   primary domain), `ADMIN_GROUP_SUPPORT` and `ADMIN_GROUP_BESTUUR`,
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
   reason and message, every e-mail address in it masked (#689): `403` with
   `SERVICE_DISABLED` is the disabled API, `403` with
   `ACCESS_TOKEN_SCOPE_INSUFFICIENT` the missing scope, `404` with
   `NOT_FOUND` on the group lookup a wrong group address in
   `ADMIN_GROUP_BESTUUR` or `ADMIN_GROUP_SUPPORT`. The page then says
   "Google kon je beheergroepen niet lezen". "Dit account heeft geen
   toegang tot het beheer" means the account is a direct member of neither
   group, or the groups hide their members.

10. The backups and the alerts:
    1. In the Hetzner Console, Security, S3 credentials, generate credentials
       named `opencash-backup`.
    2. On the server, put them in `/etc/opencash/backup/backup.env` (mode
       600, root), with the backup token of step 7:

       | Variable | Value |
       |---|---|
       | `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | the credentials of step 10.1 |
       | `BAO_TOKEN` | the backup token of step 7 |
       | `BACKUP_BUCKET`, `AWS_ENDPOINT_URL`, `AWS_DEFAULT_REGION` | already `opencash-backups`, `https://nbg1.your-objectstorage.com` and `nbg1` |

    3. Apply the 35-day lifecycle rule to the bucket once, from the server
       (the file is in this directory; copy it to `/root/` first):

       ```sh
       sudo bash -c 'set -a; . /etc/opencash/backup/backup.env; set +a
         aws s3api put-bucket-lifecycle-configuration --bucket opencash-backups \
           --lifecycle-configuration file:///root/backup-lifecycle.json
         aws s3api get-bucket-lifecycle-configuration --bucket opencash-backups'
       ```

    4. Limit the bucket to this server. Hetzner Object Storage has no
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
    5. `ALERT_TO` in `/etc/opencash/alert.env` is `ops@opencash.nl`, a
       Google Group of the team. The group's "Who can post" setting must let
       `meldingen@opencash.nl` post, or the relay's alerts bounce; send
       step 11's test mail to it too.
    6. Run `sudo systemctl start backup.service` once, read
       `journalctl -u backup.service`, and check that
       `aws s3 ls s3://opencash-backups/opencash/<time>/` on the server lists
       four objects. Then run `sudo systemctl start restore-test.service` and
       read `journalctl -u restore-test.service`.
11. Send one test mail through the relay from the server, over IPv4 with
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

12. Create the environment `production` (Settings, Environments) with you as
    required reviewer and deployment branches and tags limited to `main` and
    the tags `v*`.
13. Add two environment secrets to `production`:
    - `HETZNER_SSH_KEY`: the private half, `opencash-deploy`; then delete
      your local copy.
    - `HETZNER_KNOWN_HOSTS`: `ssh-keyscan -t ed25519 opencash.nl`, after you
      compared its fingerprint with `ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub`
      on the server.

    Set the repository variable `VITE_SENTRY_DSN` (Settings, Secrets and
    variables, Actions, Variables) to the DSN of the Sentry project
    `opencash-frontend`; the release workflow builds it into the browser
    assets of every release after it.
14. Approve the waiting Deploy run of the newest release, or run Deploy by
    hand with it when the release came before the server. The units start
    with the first deploy.
15. Once `https://opencash.nl/up` answers, set the repository variable
    `UPTIME_CHECK` to `on` (Settings, Secrets and variables, Actions,
    Variables). The Uptime workflow then fetches `/up` from GitHub every 15
    minutes; when it fails, it opens the issue "opencash.nl is down" with
    the label `deploy` unless it is open already, and it closes that
    issue once `/up` answers again. GitHub mails the issue to whoever
    watches the repository. GitHub turns off a scheduled workflow after 60
    days without repository activity, so the workflow enables itself again
    every Monday; GitHub does not define that activity, so when the
    Actions tab ever shows Uptime as disabled, enable it there.

## Secrets and where they live

| Secret | Made by | Where |
|---|---|---|
| PostgreSQL passwords of `opencash`, `opencash_rekey` and `opencash_admin` | first boot | `/etc/opencash/app.env` |
| Google OAuth client secret of the admin sign-in | step 9 | `app.env` |
| PostgreSQL password of `opencash_owner`, which owns the database | first boot | `/etc/opencash/migrate.env` (600, root) |
| `APP_KEY` | first boot | `/etc/opencash/app.env` |
| OpenBao unseal key | first boot | `/etc/openbao/unseal/unseal-1.key` (600, `openbao`), two offline copies |
| OpenBao recovery key and root token | step 7 | offline; the root token is revoked, a temporary one comes from `opencash-bao-root` |
| OpenBao app, backup and deletion tokens | step 7 | `app.env`, `backup.env`, `key-deletion.env` (600, root) |
| Backup passphrase | first boot | `/etc/opencash/backup/passphrase` (600, root), two offline copies |
| S3 credentials `opencash-backup` | step 10 | `backup.env` |
| Object Storage credentials for documents | step 9 | `app.env` |
| Sentry DSN | step 9 | `app.env` |
| Deploy key, known hosts | steps 1 and 13 | GitHub environment `production` |
| localhost CA key | first boot | `/etc/opencash/local-ca/ca.key` (600, root) |

## Changing a running server

The server keeps the archive it booted from. `sudo tar -dzf
/var/lib/opencash-setup/files.tar.gz -C /` lists every file that differs from
it. To bring a running server to a newer `root/`, decode that version's
archive from `cloud-init.yaml`, compare it the same way, install the changed
files, and reload what reads them (`systemctl daemon-reload`, nginx,
OpenBao); `opencash-first-boot` never runs twice.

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
(#682): upstream errors are needed to diagnose an outage, a token lands there
only while the app is down, the OIDC code is single-use and expires in
minutes, and only `root` and `adm` read the log, who can already read far more
on this server.

### The admin dashboard on a server from before it (#366)

A server whose first boot predates the dashboard has `opencash_admin` without a
password and outside `pg_hba.conf`. Once, as `admin`:

1. Give the user a password: `p="$(openssl rand -hex 32)"`, then
   `sudo -u postgres psql -c "ALTER ROLE opencash_admin PASSWORD '$p'"`.
2. Install the new `pg_hba.conf` from `root/` and `sudo systemctl reload postgresql`.
3. Add to `/etc/opencash/app.env`: `DB_ADMIN_URL` (as `DB_REKEY_URL`, with the
   user `opencash_admin` and `$p`), `ADMIN_HOST=admin.opencash.nl`,
   `ADMIN_GOOGLE_HD=openhospi.nl`, the two group addresses and the OAuth client
   of step 9. The app refuses to start without `DB_ADMIN_URL` and `ADMIN_HOST`.

## Restore

- **The bucket answers only the old server** (step 10.4). On a new
  host, first reset the policy: Hetzner Console, Object Storage, the
  bucket's menu, "Reset visibility/policy", Private. Wait 15 minutes, restore,
  then run step 10.4 on the new host.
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
  migrate step brings a backup taken before the running version's
  migrations up to that version, as `opencash-deploy` does. A restore with
  `pg_restore --clean` into the live database would keep every table a
  later migration made, so the next migration would fail. When the app
  works, remove the old database with
  `runuser -u postgres -- dropdb opencash_replaced`.

  When the server itself survived, take the files from
  `/var/backups/opencash/<time>/` instead of the bucket. This procedure was
  drilled on 2026-12-17 in an Ubuntu 26.04 container with PostgreSQL 18, on
  a synthetic database whose live copy had a migration and a table more than
  the backup, while a client held a lock: the restored database matched the
  backup in its migrations, rows, grants, row-level security, policies,
  triggers and functions, and kept the `CONNECT` grants; a truncated dump
  failed and left the live database as it was. The bucket download and the
  `systemctl` and `systemd-run` lines did not run in the container.
- **OpenBao:** the restore runbook of `docs/operations/openbao.md`, with
  `openbao.snap.gpg` of the same `<time>`, decrypted as above, and an offline copy of the
  unseal key.
- **The whole server:** steps 3 to 7 with the old deploy key, then the two
  restores above, the old `app.env` values (`APP_KEY` from your notes, new
  database passwords are fine), and a deploy of the running version.

## Not tested

`scripts/checks/cloud-init.sh` checks that the file parses, stays within
28 KiB, that its archive holds `root/` byte for byte under the sha256 its
`runcmd` checks, and that every script passes shellcheck;
`scripts/checks/openbao-watch.sh` runs the watch on synthetic audit lines,
a rotation and a new key included; `scripts/checks/deploy.sh` runs
`opencash-deploy` on synthetic releases with stubbed downloads, gh and units:
a first and a newer deploy, a refused return past a migration, a return to a
release with the same migrations, a release that does not answer and a sha256
mismatch. `tests/it/database.rs` pins the `migrate:status` line the refusal
reads. CI also runs `cloud-init schema` on the
packed file, with the cloud-init of the Ubuntu 26.04 archive in a container
pinned by digest. In an Ubuntu 26.04
Arm64 container, with `systemctl` and
`ufw` replaced by stubs, these ran on 2026-12-17:

- `opencash-first-boot` from start to end, with the real OpenBao and gh
  packages; `sshd -t`, `visudo -c` and `systemd-analyze verify` on the
  written files;
- PostgreSQL: a client offering X25519MLKEM768 got it, the certificate
  verified for `localhost`, TLS 1.2 refused, the app's `DATABASE_URL` signed
  in over TLS;
- OpenBao: X25519MLKEM768 on 127.0.0.1:8200, TLS 1.2 refused, the owner
  steps of step 7, a raft snapshot with the backup token, the audit log;
- nginx with a self-signed certificate in the Let's Encrypt path:
  X25519MLKEM768 negotiated, X25519 still served, TLS 1.2 refused, an
  unknown name refused, `www` and port 80 redirected to the apex, the ACME
  path served;
- `opencash-deploy` through `sudo` as `deploy`, with stubbed downloads, gh
  and units: a deploy, a newer deploy, a failed start that went back, a
  deploy of an earlier version, and refusals of a wrong token, a sha256
  mismatch, a missing release, an injected command and a missing token;
- `opencash-backup` with a stub in place of `aws` that checked each
  Content-MD5: three objects per run, AES-256 OCB packets, the dump
  decrypted and read by `pg_restore`, the run failing on a disk threshold;
  `opencash-alert` building its mail for a stub `curl`.
- `opencash-backup-check` on macOS bash against an empty folder, a fresh
  run and one older than 26 hours (fails, passes, fails).
- `opencash-backup` with the canary and `opencash-restore-test`, against
  PostgreSQL 18, the OpenBao 2.7.3 package and a stub in place of `aws`: a
  restore of a seeded schema that passed and left no folder, process or
  audit line behind, and refusals of a set that failed its `SHA256SUMS` and
  of a canary that decrypted to other text, each cleaned up; `backup-check`
  failing on a restore stamp 40 days old.

Ran on the production server on 2026-12-17: the deploy of v0.1.0 through
the Deploy workflow, with `gh attestation verify` accepting the release's
build provenance, and an OpenBao restore from a backup.

Not run anywhere: a real cloud-init boot on Hetzner, the audit log's
rotation with OpenBao reopening it, `openbao-snapshot.path` starting a
backup, systemd starting the units and timers and their sandboxing, `ufw`,
certbot against Let's Encrypt, an upload to Hetzner Object Storage, the
lifecycle rule on the bucket, a real alert mail, and the Uptime workflow
against the live site.
