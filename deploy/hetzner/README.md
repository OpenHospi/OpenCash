<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# OpenCash on one Hetzner server

One Arm64 server in Falkenstein (FSN1) runs everything until the pilot ends
(owner, 2026-12-17): the app, its queue worker and scheduler, PostgreSQL 18
and OpenBao. `cloud-init.yaml` builds it from a fresh Ubuntu 26.04 LTS image;
`.github/workflows/deploy.yml` puts a release on it. Backups go to a copy on
the server and to Object Storage in Helsinki (HEL1).

## What runs where

| Part | How | Listens on |
|---|---|---|
| nginx | Ubuntu package; serves `opencash.nl` and `admin.opencash.nl` to the app and redirects `www` to the apex; terminates TLS 1.3 with X25519MLKEM768 first, X25519 and P-256 as fallback; a Let's Encrypt ECDSA certificate | 80, 443 |
| `opencash-web.service` | the release binary, user `opencash` | 127.0.0.1:8000 |
| `opencash-queue.service` | `opencash queue:work` | none |
| `opencash-schedule.timer` | `opencash schedule:run` every minute | none |
| PostgreSQL 18 | Ubuntu package; TLS 1.3 only, X25519MLKEM768 first, scram-sha-256, `hostssl` only | localhost:5432 |
| OpenBao 2.7.3 | the release's `.deb`, user `openbao`, raft storage, static seal (`docs/operations/openbao.md`) | 127.0.0.1:8200 |
| `backup.timer` | `opencash-backup` at 02:30 | none |
| `localhost-tls.timer` | renews the localhost certificates of PostgreSQL and OpenBao | none |

The app speaks plain HTTP only to nginx on the same host; the framework has no
TLS listener (laravel-rust 0.4 `deployment.md`, "Behind a load balancer"), so
nginx terminates TLS and `TRUSTED_PROXIES=127.0.0.1`. The app reaches
PostgreSQL and OpenBao over TLS with the certificate verified against a CA
that exists only on this server and sits in the system trust store.

Ubuntu 26.04 is required: its OpenSSL 3.5 gives nginx and PostgreSQL the
X25519MLKEM768 group, and its own archive carries PostgreSQL 18.7, nginx
1.28 and restic 0.18 with security updates, so no third-party apt
repository is needed. On 24.04 (OpenSSL 3.0) neither nginx nor PostgreSQL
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

`opencash-backup` writes a `pg_dump` of the database and a raft snapshot of
OpenBao (no unseal key: the snapshot holds the keys encrypted under it), then
stores both with restic in two repositories:

- `/var/backups/opencash/restic` on the server's own disk, for a fast
  restore, kept 7 days;
- an S3 bucket in Object Storage in Helsinki (HEL1), kept 35 days, the only
  copy off the server.

restic encrypts with AES-256 and authenticates with Poly1305-AES under a
password made at first boot. Hetzner's Backups and snapshots of the whole server
stay off, because such an image holds the database, the OpenBao storage and
the unseal key together.

## Deploying and going back

A release published on GitHub runs the Deploy workflow, or you run it by hand
(Actions, Deploy, Run workflow) with a version. `release.yml` publishes with
the job's `GITHUB_TOKEN`, and an event that token causes starts no other
workflow except `workflow_dispatch` and `repository_dispatch` (GitHub Docs,
"Triggering a workflow from a workflow"), so until `release.yml` dispatches
Deploy itself, start it by hand after a release. On the server the deploy key
can only start `/usr/local/sbin/opencash-deploy`. It:

1. downloads `opencash-<version>-aarch64-unknown-linux-gnu.tar.gz` and
   `SHA256SUMS` from the release and checks the sha256;
2. checks the build provenance with `gh attestation verify`, signed by
   `.github/workflows/release.yml` for that tag, with the job's token, which
   expires with the job;
3. runs `opencash migrate --force` with the migration's database URL;
4. points `/opt/opencash/current` at the release in one rename, restarts the
   web server and the queue worker, and waits for `/api/version`;
5. switches back to the previous release when the new one does not answer.

The workflow then fetches `https://opencash.nl/api/version` from the runner
and fails unless it reads `{"version":"<version>"}`. To go back, run the
workflow with the earlier version. Migrations do not go back, so the earlier
binary runs against the newer schema.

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
   `/etc/opencash/backup/restic-password`, in two places
   (`docs/operations/openbao.md`, "The unseal key"). Without the restic
   password no backup can be read.

### OpenBao

7. As `admin`, with `BAO_ADDR` and `BAO_CACERT` from `/etc/profile.d/openbao.sh`:

   ```sh
   bao operator init -recovery-shares=1 -recovery-threshold=1
   export BAO_TOKEN=<the root token>
   bao secrets enable transit
   bao policy write opencash-app /etc/openbao/policies/opencash-app.hcl
   bao policy write opencash-backup /etc/openbao/policies/opencash-backup.hcl
   bao token create -policy=opencash-app -no-default-policy -orphan -period=768h
   bao token create -policy=opencash-backup -no-default-policy -orphan -period=768h
   bao token revoke -self
   ```

   Keep the recovery key offline with the unseal key. Put the first token in
   `OPENBAO_TOKEN` of `/etc/opencash/app.env` and the second in `BAO_TOKEN`
   of `/etc/opencash/backup/backup.env`. A periodic token lives as long as it
   is renewed within its period; the app and the backup renew neither yet.

### HTTPS, the app and the backups

8. `sudo opencash-enable-https <e-mail address>`: it accepts the Let's
   Encrypt subscriber agreement for that address, gets the certificate for
   `opencash.nl`, `www.opencash.nl` and `admin.opencash.nl`, turns on port 443 and checks that a
   client offering X25519MLKEM768 gets it.
9. Fill the empty values of `/etc/opencash/app.env` (mode 640, root and the
   `opencash` group):

   | Variable | Value |
   |---|---|
   | `OPENBAO_TOKEN` | the app token of step 7 |
   | `SENTRY_DSN`, `OTEL_*` | Sentry project `opencash-server`, as `.env.example` describes |
   | `FILESYSTEM_DISK`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_DEFAULT_REGION`, `AWS_BUCKET`, `AWS_ENDPOINT` | the Object Storage bucket for documents |

   Add the server's IPv4 address to the SMTP relay allowlist of the Google
   Workspace (`docs/ARCHITECTURE.md`, mail). `APP_KEY`, `DATABASE_URL` and
   `DB_REKEY_URL` were made at first boot; leave them.
10. Create a bucket in Object Storage in Helsinki (HEL1) and S3 credentials
    for it, and fill `/etc/opencash/backup/backup.env` (mode 600, root):

    | Variable | Value |
    |---|---|
    | `BACKUP_S3_REPOSITORY` | `s3:https://hel1.your-objectstorage.com/<bucket>/opencash` |
    | `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | the bucket's credentials |
    | `BAO_TOKEN` | the backup token of step 7 |

    Run `sudo systemctl start backup.service` once and read
    `journalctl -u backup.service`.

### GitHub

11. Create the environment `production` (Settings, Environments) with you as
    required reviewer and deployment branches and tags limited to `main` and
    the tags `v*`.
12. Add two environment secrets to `production`:
    - `HETZNER_SSH_KEY`: the private half, `opencash-deploy`; then delete
      your local copy.
    - `HETZNER_KNOWN_HOSTS`: `ssh-keyscan -t ed25519 opencash.nl`, after you
      compared its fingerprint with `ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub`
      on the server.
13. Run the Deploy workflow by hand with the newest release. The units start
    with the first deploy.

## Secrets and where they live

| Secret | Made by | Where |
|---|---|---|
| PostgreSQL passwords of `opencash` and `opencash_rekey` | first boot | `/etc/opencash/app.env`, `/etc/opencash/migrate.env` |
| `APP_KEY` | first boot | `/etc/opencash/app.env` |
| OpenBao unseal key | first boot | `/etc/openbao/unseal/unseal-1.key` (600, `openbao`), two offline copies |
| OpenBao recovery key and root token | step 7 | offline; the root token is revoked |
| OpenBao app and backup tokens | step 7 | `app.env`, `backup.env` |
| restic password | first boot | `/etc/opencash/backup/restic-password` (600, root), two offline copies |
| Object Storage credentials | step 10 | `backup.env`, `app.env` |
| Sentry DSN | step 9 | `app.env` |
| Deploy key, known hosts | steps 1 and 12 | GitHub environment `production` |
| localhost CA key | first boot | `/etc/opencash/local-ca/ca.key` (600, root) |

## Restore

- **The database:** as root:

  ```sh
  set -a; . /etc/opencash/backup/backup.env; set +a
  restic -r "$BACKUP_S3_REPOSITORY" restore latest --target /root/restore
  cd /root/restore/var/backups/opencash/stage && sha256sum -c SHA256SUMS
  systemctl stop opencash-web opencash-queue opencash-schedule.timer
  runuser -u postgres -- pg_restore --clean --if-exists -d opencash <opencash.dump
  systemctl start opencash-web opencash-queue opencash-schedule.timer
  ```

  Use `/var/backups/opencash/restic` as the repository when the server
  itself survived.
- **OpenBao:** the restore runbook of `docs/operations/openbao.md`, with
  `openbao.snap` from the same restic snapshot and an offline copy of the
  unseal key.
- **The whole server:** steps 3 to 7 with the old deploy key, then the two
  restores above, the old `app.env` values (`APP_KEY` from your notes, new
  database passwords are fine), and a deploy of the running version.

## Not tested

`scripts/checks/cloud-init.sh` checks that the file parses, fits 32 KiB,
and that every script passes shellcheck; `cloud-init schema` (cloud-init
26.2) accepts it. In an Ubuntu 26.04 Arm64 container, with `systemctl` and
`ufw` replaced by stubs, these ran on 2026-12-17:

- `opencash-first-boot` from start to end, with the real OpenBao and gh
  packages; `sshd -t` and `visudo -c` on the written files;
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
- `opencash-backup` twice, with a second local directory standing in for
  the bucket, and the database restore above.

Not run anywhere: a real cloud-init boot on Hetzner, systemd starting the
units and timers and their sandboxing, `ufw`, certbot against Let's
Encrypt, `gh attestation verify` against a real OpenCash release, a deploy
through the action, a restic upload to Hetzner Object Storage, and an
OpenBao restore from that backup.
