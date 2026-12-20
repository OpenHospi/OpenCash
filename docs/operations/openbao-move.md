<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Moving OpenBao to its own server

This runbook moves OpenBao from the app server `OpenCash` (CAX21, FSN1) to
the server `opencash-openbao` (CAX11, FSN1, `168.119.158.197`). That server
exists already, with the firewall `opencash-openbao` (only TCP 22 in), the
SSH key `opencash` and the label `role=openbao`, but without user data or a
network (#367, owner, 2026-12-19). It moves the existing OpenBao: a raft
snapshot of the old instance and its static unseal key go from the app
server to the new server, so every Transit key, policy and token, and the
owner's recovery key, come across unchanged. No new key is made, the
database stays as it is, and no step needs the owner's recovery key or a
root token (owner, 2026-12-19: "we gaan ook zeker geen nieuwe key maken").
It runs once; `deploy/hetzner/README.md` describes the two servers as they
are afterwards.

Every step ends with a check. Go on only when the check prints what the step
says; otherwise run the step's rollback and stop.

## Downtime

| Step | What it touches | App down? |
|---|---|---|
| 1. Network | attaches both servers to a private network | no |
| 2. Firewall | read only | no |
| 3. App server files | the server files of `main`, not the app, PostgreSQL or nginx | no; backups pause until step 8 |
| 4. OpenBao server | rebuilds `opencash-openbao` | no |
| 5. Trust | the CA and a host key on the app server | no |
| 6. Alerts | one test mail | no |
| 7. The move | stops the app, moves OpenBao, points the app at it, starts the app | **yes**, about 5 minutes |
| 8. Backups back on | the backup timers, one backup and one restore test | no |
| 9. Old OpenBao off | the app server's local OpenBao | no; cannot be undone |

Step 7 is the only step that stops and restarts the app. It is down from
its first command (`systemctl stop`) until the restart at its end: a
snapshot of a few seconds, the restore on the new server in under a minute,
the checks and the restart. No Deploy run and no approval are needed.

## Before you start

Run it from a checkout of `main` that holds `deploy/hetzner/openbao/`, with
the `hcloud` context `opencash` active, and with `jq`, `yq` and `nc` on your
machine. `ssh opencash` signs in as `admin` on the app server. Add the
OpenBao server to `~/.ssh/config`:

```text
Host opencash-openbao
  HostName 168.119.158.197
  User admin
```

The addresses on the private network are fixed in the server files:
`10.0.0.2` for the app server, `10.0.0.3` for OpenBao.

Check the starting point:

```sh
hcloud network list -o noheader
hcloud server describe opencash-openbao -o json | jq -c '{status, private_net, firewalls: [.public_net.firewalls[].id]}'
curl -fsS https://app.opencash.nl/api/version
ssh opencash 'systemctl is-active openbao opencash-web'
```

Expected: no network; `{"status":"running","private_net":[],"firewalls":[12408311]}`;
`{"version":"<running version>"}`; `active` twice.

## 1. The network

```sh
hcloud network create --name opencash --ip-range 10.0.0.0/16 \
  --label project=opencash --label env=production --label owner=openhospi
hcloud network add-subnet opencash --type cloud --network-zone eu-central --ip-range 10.0.0.0/24
hcloud server attach-to-network OpenCash --network opencash --ip 10.0.0.2
hcloud server attach-to-network opencash-openbao --network opencash --ip 10.0.0.3
```

Each command ends with a line such as `Network 1234567 created` or
`Server 181784522 attached to Network 1234567`. The gateway is `10.0.0.1`,
the first address of the range (Hetzner Docs, Networks FAQ). A Hetzner Cloud
Firewall does not filter the private network ("Not yet, because we consider
the private networks to be secure", Firewalls FAQ), so `ufw` on the OpenBao
server lets only `10.0.0.2` reach port 8200 (step 4).

Check:

```sh
hcloud network describe opencash -o json | jq -c '(.servers | length), (.subnets[] | {ip_range, network_zone, gateway})'
ssh opencash 'ip -4 -o addr show | grep -o " 10\.0\.0\.2/[0-9]*"'
```

Expected: `2`, then `{"ip_range":"10.0.0.0/24","network_zone":"eu-central","gateway":"10.0.0.1"}`,
then ` 10.0.0.2/32`.

When the last command prints nothing, the running image did not configure
the new interface. Give it DHCP and run the check again:

```sh
ssh opencash 'set -e; iface="$(ip -o link show | awk -F": " "\$2 != \"lo\" && \$2 != \"eth0\" { print \$2; exit }")"
  printf "network:\n  version: 2\n  ethernets:\n    %s:\n      dhcp4: true\n" "$iface" |
    sudo tee /etc/netplan/60-opencash-private.yaml >/dev/null
  sudo chmod 600 /etc/netplan/60-opencash-private.yaml && sudo netplan apply'
```

`opencash-openbao` needs no such step: step 4 rebuilds it, and its first
boot configures the interface.

**Rollback:**

```sh
hcloud server detach-from-network OpenCash --network opencash
hcloud server detach-from-network opencash-openbao --network opencash
hcloud network delete opencash
ssh opencash 'sudo rm -f /etc/netplan/60-opencash-private.yaml && sudo netplan apply'
```

## 2. The firewall of the OpenBao server

It exists and is applied. Check:

```sh
hcloud firewall describe opencash-openbao -o json |
  jq -c '[.rules[] | {direction, protocol, port}], [.applied_to[] | .server.id]'
```

Expected: `[{"direction":"in","protocol":"tcp","port":"22"}]` and `[181784522]`.

When it differs, set it to that one rule (for a new server, `create` first):

```sh
hcloud firewall create --name opencash-openbao --label project=opencash --label env=production --label owner=openhospi
hcloud firewall replace-rules opencash-openbao --rules-file - <<'JSON'
[{"direction": "in", "protocol": "tcp", "port": "22", "source_ips": ["0.0.0.0/0", "::/0"], "description": "tcp 22"}]
JSON
hcloud firewall apply-to-resource opencash-openbao --type server --server opencash-openbao
```

**Rollback:** none needed; the step only reads.

## 3. The app server's new files

The app server gets the files of `deploy/hetzner/root/` as `main` has them.
The production server was built before cloud-init kept its archive, so it
has no `/var/lib/opencash-setup/`, and its files are older than `main` in
more places than this move. This step saves the current version of every
file the archive holds, compares, unpacks, and keeps the archive as the one
the server compares against from now on.

The app keeps running on the local OpenBao until step 7, and nothing in this
step restarts it, PostgreSQL or nginx. The new backup script already talks
to `10.0.0.3`, so the backup timers and the old snapshot trigger pause until
step 8.

Copy the archive to the server and pause the backups:

```sh
yq '.write_files[] | select(.path == "/var/lib/opencash-setup/files.tar.gz") | .content' \
  deploy/hetzner/cloud-init.yaml | base64 -d >/tmp/opencash-files.tar.gz
ssh opencash 'cat >/tmp/files.tar.gz' </tmp/opencash-files.tar.gz
rm /tmp/opencash-files.tar.gz
ssh opencash 'set -e; sudo systemctl stop backup.timer backup-check.timer restore-test.timer
  sudo systemctl disable --now openbao-snapshot.path'
```

Save the server's own version of every file in the archive, and the list of
the archive's files the server does not have yet. Then compare by content:

```sh
ssh opencash sudo bash -s <<'SH'
set -euo pipefail
install -d -m 700 /var/lib/opencash-setup
cd /
tar -tzf /tmp/files.tar.gz | grep -v '/$' | sed 's|^\./||' >/var/lib/opencash-setup/archive.list
while read -r p; do [[ -e /$p || -L /$p ]] && echo "$p"; done </var/lib/opencash-setup/archive.list \
  >/var/lib/opencash-setup/before-367.list
grep -vxF -f /var/lib/opencash-setup/before-367.list /var/lib/opencash-setup/archive.list \
  >/var/lib/opencash-setup/new-367.list || true
tar -czf /var/lib/opencash-setup/files.before-367.tar.gz -C / -T /var/lib/opencash-setup/before-367.list
chmod 600 /var/lib/opencash-setup/*
work="$(mktemp -d)"
tar -xzf /tmp/files.tar.gz -C "$work"
while read -r p; do cmp -s "$work/$p" "/$p" || echo "CHANGED /$p"; done </var/lib/opencash-setup/before-367.list
sed 's|^|NEW /|' /var/lib/opencash-setup/new-367.list
rm -r "$work"
SH
```

Expected, exactly these lines and no other:

```text
CHANGED /etc/opencash/postgres/opencash.conf
CHANGED /etc/opencash/postgres/pg_hba.conf
CHANGED /etc/systemd/system/backup-check.service
CHANGED /etc/systemd/system/backup.service
CHANGED /etc/systemd/system/key-deletion.service
CHANGED /etc/systemd/system/localhost-tls.service
CHANGED /etc/systemd/system/localhost-tls.timer
CHANGED /etc/systemd/system/opencash-.service.d/opencash.conf
CHANGED /etc/systemd/system/restore-test.service
CHANGED /usr/local/sbin/opencash-alert
CHANGED /usr/local/sbin/opencash-backup
CHANGED /usr/local/sbin/opencash-backup-check
CHANGED /usr/local/sbin/opencash-deploy
CHANGED /usr/local/sbin/opencash-enable-https
CHANGED /usr/local/sbin/opencash-first-boot
CHANGED /usr/local/sbin/opencash-local-tls
CHANGED /usr/local/sbin/opencash-restore-test
NEW /etc/systemd/system/backup-new-key.service
NEW /etc/systemd/system/backup-new-key.timer
NEW /etc/systemd/system/opencash-congressus.service
NEW /usr/local/sbin/opencash-backup-new-key
NEW /usr/local/sbin/opencash-bao-tokens
```

What each needs, and why none of it is unsafe now:

| File | From | Effect on the running server |
|---|---|---|
| `postgres/opencash.conf` | #429 | a comment; PostgreSQL reads its own copy in `conf.d`, nothing to reload |
| `postgres/pg_hba.conf` | #453 | the `opencash_admin` line; the live `/etc/postgresql/18/main/pg_hba.conf` has it already, nothing to reload |
| `backup.service`, `restore-test.service`, `key-deletion.service`, `opencash-.service.d/opencash.conf` | #1065, #429 | no `openbao.service` in the ordering; `daemon-reload`, no restart |
| `localhost-tls.*`, `opencash-local-tls` | #1065 | renews only the PostgreSQL certificate; the old OpenBao's runs to 2028-01-18 and goes in step 9 |
| `backup-check.service`, `opencash-backup-check` | #1065 | also alerts above 70% disk (the disk is at 6%) |
| `opencash-backup`, `opencash-restore-test`, `backup-new-key.*`, `opencash-backup-new-key` | #1065 | the backups through the private network; paused until step 8 |
| `opencash-alert` | #1065 | names the server in the subject |
| `opencash-deploy`, `opencash-congressus.service` | #1064 | the Congressus queue worker; the next Deploy (the release with #1064) restarts it, so it is enabled below, not started |
| `opencash-enable-https` | #429 | the SPDX header |
| `opencash-first-boot` | #1065, #1064 | runs only on a new server; its new steps for this server are the commands below |
| `opencash-bao-tokens` | #1065 | for a new OpenBao server; the move does not use it |

Unpack, enable the Congressus worker for the next Deploy, make the restore
test's key and point the backups at the new address:

```sh
ssh opencash 'set -e; sudo tar -xzf /tmp/files.tar.gz -C / --no-same-owner
  sudo install -m 600 /tmp/files.tar.gz /var/lib/opencash-setup/files.tar.gz && rm /tmp/files.tar.gz
  sudo systemctl daemon-reload
  sudo systemctl enable opencash-congressus.service
  sudo test -s /etc/opencash/backup/restore-test.key ||
    sudo ssh-keygen -q -t ed25519 -N "" -C opencash-restore-test -f /etc/opencash/backup/restore-test.key
  sudo grep -q "^BAO_ADDR=" /etc/opencash/backup/backup.env ||
    echo "BAO_ADDR=https://10.0.0.3:8200" | sudo tee -a /etc/opencash/backup/backup.env >/dev/null'
```

Check:

```sh
ssh opencash sudo bash -s <<'SH'
set -euo pipefail
work="$(mktemp -d)"
tar -xzf /var/lib/opencash-setup/files.tar.gz -C "$work"
while read -r p; do cmp -s "$work/$p" "/$p" || echo "DIFFERS /$p"; done </var/lib/opencash-setup/archive.list | wc -l
rm -r "$work"
grep -c '^BAO_ADDR=https://10.0.0.3:8200$' /etc/opencash/backup/backup.env
cut -d' ' -f1,3 /etc/opencash/backup/restore-test.key.pub
systemctl is-enabled opencash-congressus.service
systemctl is-active opencash-web openbao backup.timer opencash-congressus.service || true
SH
```

Expected: `0`, `1`, `ssh-ed25519 opencash-restore-test`, `enabled`, then
`active`, `active`, `inactive`, `inactive`.

**Rollback:** put the saved files back and remove the new ones.

```sh
ssh opencash sudo bash -s <<'SH'
set -euo pipefail
tar -xzf /var/lib/opencash-setup/files.before-367.tar.gz -C / --no-same-owner
systemctl disable opencash-congressus.service
while read -r p; do rm -f "/$p"; done </var/lib/opencash-setup/new-367.list
rm -f /var/lib/opencash-setup/files.tar.gz
systemctl daemon-reload
systemctl enable --now openbao-snapshot.path
systemctl start backup.timer backup-check.timer restore-test.timer
SH
```

## 4. The OpenBao server

Fill the two public keys into a copy of its cloud-init file: the owner's
key `opencash` for `admin`, and the app server's restore-test key.

```sh
user_data="$(mktemp)"
owner_key="$(hcloud ssh-key describe opencash -o json | jq -r .public_key)"
restore_key="$(ssh opencash sudo cat /etc/opencash/backup/restore-test.key.pub)"
sed -e "s|ssh-ed25519 REPLACE-WITH-THE-OWNER-PUBLIC-KEY owner|$owner_key|" \
  -e "s|ssh-ed25519 REPLACE-WITH-THE-RESTORE-TEST-PUBLIC-KEY opencash-restore-test|$restore_key|" \
  deploy/hetzner/openbao/cloud-init.yaml >"$user_data"
grep -c REPLACE-WITH "$user_data"
wc -c <"$user_data"
```

Expected: `0`, and a size of at most 32768.

Rebuild the server with it. "Rebuild a Server from an Image" takes
`user_data` (Hetzner Cloud API reference), and `hcloud server rebuild` passes
it with `--user-data-from-file` (hcloud 1.72; it asks no confirmation). The
rebuild keeps the server's addresses, firewall and network, so the first
boot already has `10.0.0.3`; it erases the disk, which holds nothing yet.

```sh
hcloud server rebuild --image ubuntu-26.04 --user-data-from-file "$user_data" opencash-openbao
rm "$user_data"
ssh-keygen -R 168.119.158.197
sleep 60
ssh -o StrictHostKeyChecking=accept-new opencash-openbao 'cloud-init status --wait; sudo tail -n 3 /var/log/cloud-init-output.log'
```

The rebuild prints `Server 181784522 rebuilt with image ubuntu-26.04`.
`cloud-init status --wait` ends with `status: done`. When SSH refuses at
first, the server is still booting; wait and try again. `status: error`
means the first boot failed: read the whole log
(`sudo cat /var/log/cloud-init-output.log`), fix the file, and rebuild
again.

Check:

```sh
ssh opencash-openbao 'systemctl is-active openbao openbao-watch.timer openbao-tls.timer unattended-upgrades
  sudo ufw status | grep -E "^(22|10\.0\.0\.3 8200)"
  bash -lc "bao status -format=json | jq -c \"{initialized, sealed}\""
  ss -Htln "sport = :8200" | awk "{print \$4}"
  ip -4 -o addr show | grep -o " 10\.0\.0\.3/[0-9]*"'
nc -vz -w 5 168.119.158.197 8200
```

Expected: `active` four times; a `22/tcp LIMIT` line and a
`10.0.0.3 8200/tcp ALLOW 10.0.0.2` line; `{"initialized":false,"sealed":true}`
(`bao status` runs in a login shell, because `/etc/profile.d` sets
`BAO_ADDR`); `10.0.0.3:8200` as the only listener on port 8200;
` 10.0.0.3/32`; and `nc` fails (a timeout), because the firewall lets only
SSH in.

Step 7 replaces the unseal key the first boot made with the old one.

**Rollback:** rebuild the server once more; it holds no data until step 7.
To leave it bare: `hcloud server rebuild --image ubuntu-26.04 opencash-openbao`.

## 5. Trust between the two

The app server trusts OpenBao's CA, which may only sign `10.0.0.3`,
`127.0.0.1` and `openbao.invalid` (name constraints, RFC 5280 4.2.1.10):

```sh
ssh opencash-openbao cat /usr/local/share/ca-certificates/opencash-openbao-ca.crt |
  ssh opencash 'sudo tee /usr/local/share/ca-certificates/opencash-openbao-ca.crt >/dev/null && sudo update-ca-certificates'
```

`update-ca-certificates` prints `1 added, 0 removed; done.`

The restore test signs in to the OpenBao server as `restore-test`, and step
7 as `admin`. Record its host key on the app server for both:

```sh
ssh opencash 'set -e; sudo ssh-keyscan -t ed25519 10.0.0.3 2>/dev/null | sudo tee /etc/opencash/backup/known_hosts >/dev/null
  install -d -m 700 ~/.ssh; sudo cat /etc/opencash/backup/known_hosts >>~/.ssh/known_hosts'
```

Check:

```sh
ssh opencash-openbao openssl x509 -noout -fingerprint -sha256 -in /usr/local/share/ca-certificates/opencash-openbao-ca.crt
ssh opencash openssl x509 -noout -fingerprint -sha256 -in /usr/local/share/ca-certificates/opencash-openbao-ca.crt
ssh opencash 'echo | openssl s_client -connect 10.0.0.3:8200 -tls1_3 -groups X25519MLKEM768 -verify_ip 10.0.0.3 \
  -CAfile /usr/local/share/ca-certificates/opencash-openbao-ca.crt 2>&1 | grep -E "Negotiated TLS1.3 group|Verify return code"'
ssh opencash 'curl -fsS --tlsv1.3 --curves X25519MLKEM768 https://10.0.0.3:8200/v1/sys/health?uninitcode=200\&sealedcode=200 | jq -c "{initialized, sealed}"'
ssh opencash 'sudo ssh-keygen -lf /etc/opencash/backup/known_hosts | cut -d" " -f2; ssh-keygen -l -F 10.0.0.3 | grep -o "SHA256:[^ ]*"'
ssh opencash-openbao ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub | cut -d" " -f2
```

Expected: the two CA fingerprints are equal;
`Negotiated TLS1.3 group: X25519MLKEM768` and `Verify return code: 0 (ok)`;
`{"initialized":false,"sealed":true}` from the system trust store; and the
three host key fingerprints are equal.

**Rollback:**

```sh
ssh opencash 'sudo rm -f /usr/local/share/ca-certificates/opencash-openbao-ca.crt /etc/opencash/backup/known_hosts
  sudo update-ca-certificates --fresh; ssh-keygen -R 10.0.0.3'
```

## 6. Alerts from the OpenBao server

The OpenBao server mails `ALERT_TO` through the Google Workspace relay,
which knows a server by its address. The owner adds `168.119.158.197` to the
relay's allow-list (Workspace Admin, Gmail, Routing, SMTP relay service).
This is the owner's only part, and the move does not wait for it: without
it only the OpenBao server's alert mails stay away. Then:

```sh
ssh opencash-openbao 'sudo systemctl start alert@relay-test.service; systemctl is-failed alert@relay-test.service'
```

Check: the command prints `inactive` (it ran and succeeded), and a mail with
the subject `[OpenCash] opencash-openbao: relay-test failed` reaches
`ops@opencash.nl` within a few minutes. `failed` means the relay refused:
read `journalctl -u alert@relay-test.service` and check the allow-list.

**Rollback:** none needed.

## 7. The move

**The app is down from the first command of this step until the restart at
its end, about 5 minutes.** The old OpenBao keeps running through this
step and step 8, so the rollback can return to it.

Stop the app and everything else that uses OpenBao, keep a copy of
`app.env`, and stage the old instance's snapshot and its unseal key in a
root-only folder on the app server. The snapshot is taken with the backup's
own token, whose policy allows it; nothing is printed:

```sh
ssh opencash 'set -e; sudo cp -p /etc/opencash/app.env /etc/opencash/app.env.before-367
  sudo systemctl stop opencash-schedule.timer opencash-schedule key-deletion.timer opencash-web opencash-queue opencash-ssr'
ssh opencash sudo bash -s <<'SH'
set -euo pipefail
umask 077
install -d -m 700 /root/openbao-move
BAO_ADDR=https://127.0.0.1:8200 BAO_CACERT=/usr/local/share/ca-certificates/opencash-local-ca.crt \
  BAO_TOKEN="$(sed -n 's/^BAO_TOKEN=//p' /etc/opencash/backup/backup.env)" \
  bao operator raft snapshot save /root/openbao-move/openbao.snap
install -m 600 /etc/openbao/unseal/unseal-1.key /root/openbao-move/unseal-1.key
stat -c '%n %s' /root/openbao-move/openbao.snap /root/openbao-move/unseal-1.key
SH
```

Expected: `/root/openbao-move/openbao.snap` with some tens of kilobytes and
`/root/openbao-move/unseal-1.key 32`.

Send both from the app server to the OpenBao server: the app server writes
them as a tar stream to its SSH session with you, and your machine pipes
that stream into its SSH session with the OpenBao server. The stream passes
your machine encrypted on both legs, and is neither stored nor shown there.
The app server's `sshd` refuses agent forwarding (`AllowAgentForwarding
no`), so it cannot sign in to the OpenBao server itself. On the OpenBao
server `opencash-bao-migrate` puts the old unseal key in place, initialises
OpenBao once to get a token that may restore, and restores the snapshot over
it with `-force` (OpenBao docs, `operator raft snapshot restore`). The
throwaway root token and recovery key it gets are never printed and are
gone after the restore; the old instance's own come across.

```sh
ssh opencash 'sudo tar -c -C /root/openbao-move unseal-1.key openbao.snap' |
  ssh opencash-openbao 'sudo opencash-bao-migrate'
ssh opencash 'sudo shred -u /root/openbao-move/unseal-1.key /root/openbao-move/openbao.snap && sudo rmdir /root/openbao-move'
```

Expected: `opencash-bao-migrate: the old OpenBao runs here, unsealed with
its own key`. It refuses, and changes nothing, when the OpenBao there was
initialised already. The watch on the OpenBao server sees the throwaway
root token at work, so a mail from `openbao-watch.service` follows within
five minutes; that one is expected.

Check, on the app server, that the old tokens work on the new instance:
the app's and the backup's tokens renew themselves, as they do every day, and the backup's token encrypts and
decrypts the synthetic `restore-canary` (no vereniging key is touched):

```sh
cmp -s <(ssh opencash sudo sha256sum </dev/null /etc/openbao/unseal/unseal-1.key | cut -d" " -f1) \
  <(ssh opencash-openbao sudo sha256sum </dev/null /etc/openbao/unseal/unseal-1.key | cut -d" " -f1) && echo same-unseal-key
ssh opencash sudo bash -s <<'SH'
set -euo pipefail
bao() {
  curl -fsS --tlsv1.3 --curves X25519MLKEM768 -H @<(printf 'X-Vault-Token: %s\n' "$1") \
    -X "$2" "https://10.0.0.3:8200/v1/$3" "${@:4}"
}
app="$(sed -n 's/^OPENBAO_TOKEN=//p' /etc/opencash/app.env)"
backup="$(sed -n 's/^BAO_TOKEN=//p' /etc/opencash/backup/backup.env)"
curl -fsS --tlsv1.3 https://10.0.0.3:8200/v1/sys/health | jq -c '{initialized, sealed}'
bao "$app" POST auth/token/renew-self | jq -c '.auth.policies'
bao "$backup" POST auth/token/renew-self | jq -c '.auth.policies'
ct="$(bao "$backup" POST transit/encrypt/restore-canary -d '{"plaintext":"bW92ZQ=="}' | jq -r .data.ciphertext)"
bao "$backup" POST transit/decrypt/restore-canary -d "$(jq -nc --arg c "$ct" '{ciphertext: $c}')" |
  jq -r .data.plaintext | base64 -d; echo
SH
```

Expected: `same-unseal-key`, `{"initialized":true,"sealed":false}`,
`["opencash-app"]`, `["opencash-backup"]` and `move`.

Point the app at the new instance and start it. The restart reads the new
address and the system trust store with the new CA; the tokens in
`app.env`, `backup.env` and `key-deletion.env` stay as they are:

```sh
ssh opencash 'set -e; sudo sed -i "s|^OPENBAO_ADDR=.*|OPENBAO_ADDR=https://10.0.0.3:8200|" /etc/opencash/app.env
  sudo grep -h "^OPENBAO_ADDR=\|^BAO_ADDR=" /etc/opencash/app.env /etc/opencash/backup/backup.env
  sudo systemctl start opencash-ssr opencash-web opencash-queue opencash-schedule.timer key-deletion.timer
  sleep 10; systemctl is-active opencash-ssr opencash-web opencash-queue opencash-schedule.timer key-deletion.timer'
curl -fsS https://app.opencash.nl/api/version
```

Expected: `OPENBAO_ADDR=https://10.0.0.3:8200`,
`BAO_ADDR=https://10.0.0.3:8200`, `active` five times, and `/api/version`
answers. **Here the app is back.** Sign in to an existing vereniging and
open a page with encrypted fields (Leden, Relaties or a bank account): the
names show, so the vereniging's Transit key works on the new server.

**Rollback** (only while no vereniging was created on the new instance;
the app goes down again for about a minute):

```sh
ssh opencash 'set -e; sudo systemctl stop opencash-schedule.timer opencash-schedule key-deletion.timer opencash-web opencash-queue opencash-ssr
  sudo cp -p /etc/opencash/app.env.before-367 /etc/opencash/app.env
  systemctl is-active openbao
  sudo systemctl start opencash-ssr opencash-web opencash-queue opencash-schedule.timer key-deletion.timer'
ssh opencash-openbao sudo systemctl stop openbao
curl -fsS https://app.opencash.nl/api/version
```

Then run the rollback of step 3, and of step 4 to erase the new server,
which holds a copy of the old unseal key.

## 8. Backups back on

```sh
ssh opencash 'set -e; sudo systemctl start backup.timer backup-check.timer restore-test.timer
  sudo systemctl enable --now backup-new-key.timer
  sudo systemctl start backup.service; sudo journalctl -u backup.service -n 3 --no-pager -o cat
  sudo bash -c "set -a; . /etc/opencash/backup/backup.env; set +a; aws s3 ls s3://\$BACKUP_BUCKET/opencash/ | tail -n 1"
  sudo systemctl start restore-test.service; sudo journalctl -u restore-test.service -n 3 --no-pager -o cat
  systemctl is-active backup.timer backup-check.timer restore-test.timer backup-new-key.timer'
```

Expected: the backup ends with `opencash-backup: <time> stored`, the bucket
lists that time, the restore test ends with `opencash-restore-test: <time>
restored and checked`, and `active` four times. The restore test restores
the snapshot on the OpenBao server, so it also shows that the moved
instance's own snapshot restores with its key.

**Rollback:** `sudo systemctl stop backup.timer backup-check.timer
restore-test.timer backup-new-key.timer`, then the rollback of step 7.

## 9. OpenBao off the app server

**This step cannot be undone.** Run it only after steps 7 and 8 passed and
the next nightly backup and `backup-check` ran without an alert.

Remove the old instance, its copy of the unseal key and its files. The key
itself lives on: it is the OpenBao server's key now, and the owner keeps the
offline copies and the recovery key as they are.

```sh
ssh opencash 'set -e
  sudo systemctl disable --now openbao.service openbao-watch.timer
  sudo shred -u /etc/openbao/unseal/unseal-1.key /etc/opencash/app.env.before-367
  sudo apt-get purge -y openbao
  sudo rm -r /etc/openbao /var/lib/openbao /var/log/openbao /var/lib/openbao-watch /etc/opencash/openbao \
    /etc/systemd/system/openbao.service.d
  sudo rm -f /etc/systemd/system/openbao-snapshot.path /etc/systemd/system/openbao-watch.service \
    /etc/systemd/system/openbao-watch.timer /usr/local/sbin/opencash-bao-watch /usr/local/sbin/opencash-bao-root \
    /etc/profile.d/openbao.sh /etc/logrotate.d/openbao /var/lib/opencash-setup/files.before-367.tar.gz \
    /var/lib/opencash-setup/before-367.list /var/lib/opencash-setup/new-367.list
  sudo systemctl daemon-reload
  ! id openbao 2>/dev/null || sudo userdel openbao'
hcloud server add-label --overwrite OpenCash role=app-db
```

Check:

```sh
ssh opencash 'dpkg -s openbao >/dev/null 2>&1 && echo still-installed; ss -ltn | grep -c ":8200 " || true'
curl -fsS https://app.opencash.nl/api/version
```

Expected: no `still-installed`, `0` listeners on 8200, and `/api/version`
still answers.

**Rollback:** none. Should the new OpenBao fail after this step, restore it
from the newest backup (`docs/operations/openbao.md`, Restore).

## 10. Record it

Comment on #367 with the date and the output of the checks of steps 4, 5,
7, 8 and 9 (no token, key or IBAN in it).

## Who needs what

No step needs the owner's recovery key or a root token. The snapshot is
taken with the backup's own token, the restore on the new server uses the
root token of a throwaway initialisation that the restore itself replaces,
and the old tokens of the app, the backup and the key deletion come across
in the snapshot. The policies come across unchanged, so no policy is
written. The owner's only part is the relay allow-list in step 6, which the
move does not wait for.
