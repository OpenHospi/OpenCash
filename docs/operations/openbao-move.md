<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Moving OpenBao to its own server

This runbook moves OpenBao from the app server `OpenCash` (CAX21, FSN1) to
the server `opencash-openbao` (CAX11, FSN1), which exists already with the
firewall `opencash-openbao` (only TCP 22 in) and the SSH key `opencash`, but
without user data or a network (#367, owner, 2026-12-19). No vereniging uses
production yet, so OpenBao starts empty and the production database is
rebuilt; no snapshot is carried over. It runs once; `deploy/hetzner/README.md`
describes the two servers as they are afterwards.

Run it from a checkout of `main` that holds `deploy/hetzner/openbao/`, with
the `hcloud` context `opencash` active. `ssh opencash` signs in as `admin` on
the app server. Add the OpenBao server to your `~/.ssh/config`:

```text
Host opencash-openbao
  HostName 168.119.158.197
  User admin
```

The addresses on the private network are fixed in the server files:
`10.0.0.2` for the app server and `10.0.0.3` for OpenBao.

## 1. The network

```sh
hcloud network create --name opencash --ip-range 10.0.0.0/16 \
  --label project=opencash --label env=production --label owner=openhospi
hcloud network add-subnet opencash --type cloud --network-zone eu-central --ip-range 10.0.0.0/24
hcloud server attach-to-network OpenCash --network opencash --ip 10.0.0.2
hcloud server attach-to-network opencash-openbao --network opencash --ip 10.0.0.3
hcloud network describe opencash
```

The gateway is `10.0.0.1`, the first address of the range (Hetzner Docs,
Networks FAQ). A Hetzner Cloud Firewall does not filter the private network
("Not yet, because we consider the private networks to be secure", Firewalls
FAQ), so `ufw` on the OpenBao server lets only `10.0.0.2` reach port 8200.

On the app server, check that the private interface has its address:

```sh
ssh opencash 'ip -4 -o addr show | grep " 10\.0\.0\.2/"'
```

When the line is missing, the image did not configure the interface it got
after its first boot. Give it DHCP and check again:

```sh
ssh opencash 'set -e; iface="$(ip -o link show | awk -F": " "\$2 != \"lo\" && \$2 != \"eth0\" { print \$2; exit }")"
  printf "network:\n  version: 2\n  ethernets:\n    %s:\n      dhcp4: true\n" "$iface" |
    sudo tee /etc/netplan/60-opencash-private.yaml >/dev/null
  sudo chmod 600 /etc/netplan/60-opencash-private.yaml && sudo netplan apply'
```

## 2. The firewall of the OpenBao server

It exists and is applied. Check that it has one rule, TCP 22 in:

```sh
hcloud firewall describe opencash-openbao
```

For a new server it is:

```sh
hcloud firewall create --name opencash-openbao --label project=opencash --label env=production --label owner=openhospi
hcloud firewall add-rule opencash-openbao --direction in --protocol tcp --port 22 \
  --source-ips 0.0.0.0/0 --source-ips ::/0 --description "tcp 22"
hcloud firewall apply-to-resource opencash-openbao --type server --server opencash-openbao
```

## 3. The app server's new files

The app server gets the files of the new `deploy/hetzner/root/`: the backup
through the private network, the new-key check, the restore test over SSH,
`opencash-bao-tokens`, the alert mail with the server's name, and units
without `openbao.service`. List what differs, then unpack the archive over
`/` and keep it as the one the server compares against:

```sh
yq '.write_files[] | select(.path == "/var/lib/opencash-setup/files.tar.gz") | .content' \
  deploy/hetzner/cloud-init.yaml | base64 -d >/tmp/opencash-files.tar.gz
ssh opencash 'cat >/tmp/files.tar.gz' </tmp/opencash-files.tar.gz
ssh opencash 'sudo tar -dzf /tmp/files.tar.gz -C / 2>&1 | sed -n "s/: .*//p" | sort -u'
ssh opencash 'set -e; sudo tar -xzf /tmp/files.tar.gz -C / --no-same-owner
  sudo install -m 600 /tmp/files.tar.gz /var/lib/opencash-setup/files.tar.gz && rm /tmp/files.tar.gz
  sudo systemctl daemon-reload'
```

Then make the restore test's SSH key and point the backups at the new
address:

```sh
ssh opencash 'set -e
  sudo test -s /etc/opencash/backup/restore-test.key ||
    sudo ssh-keygen -q -t ed25519 -N "" -C opencash-restore-test -f /etc/opencash/backup/restore-test.key
  sudo grep -q "^BAO_ADDR=" /etc/opencash/backup/backup.env ||
    echo "BAO_ADDR=https://10.0.0.3:8200" | sudo tee -a /etc/opencash/backup/backup.env >/dev/null'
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
! grep -n REPLACE-WITH "$user_data"
wc -c "$user_data"    # at most 32768
```

Rebuild the server with it. "Rebuild a Server from an Image" takes
`user_data` (Hetzner Cloud API reference), and `hcloud server rebuild` passes
it with `--user-data-from-file` (hcloud 1.72). The rebuild keeps the server's
addresses and its network, so the first boot already has `10.0.0.3`; it
erases the disk, which holds nothing yet.

```sh
hcloud server rebuild --image ubuntu-26.04 --user-data-from-file "$user_data" opencash-openbao
rm "$user_data"
ssh-keygen -R 168.119.158.197
ssh -o StrictHostKeyChecking=accept-new opencash-openbao 'cloud-init status --wait; sudo tail -n 20 /var/log/cloud-init-output.log'
ssh opencash-openbao 'systemctl is-active openbao openbao-watch.timer openbao-tls.timer; sudo ufw status; bao status || true'
```

`bao status` reads `Initialized false`. From your own machine, port 8200
must not answer: `nc -vz -w 5 168.119.158.197 8200` fails.

Label it by what it runs:

```sh
hcloud server add-label --overwrite opencash-openbao role=openbao
```

## 5. Trust between the two

The app server trusts OpenBao's CA, which may only sign `10.0.0.3`,
`127.0.0.1` and `openbao.invalid` (name constraints, RFC 5280 4.2.1.10):

```sh
ssh opencash-openbao cat /usr/local/share/ca-certificates/opencash-openbao-ca.crt |
  ssh opencash 'sudo tee /usr/local/share/ca-certificates/opencash-openbao-ca.crt >/dev/null && sudo update-ca-certificates'
ssh opencash-openbao openssl x509 -noout -fingerprint -sha256 -in /usr/local/share/ca-certificates/opencash-openbao-ca.crt
ssh opencash openssl x509 -noout -fingerprint -sha256 -in /usr/local/share/ca-certificates/opencash-openbao-ca.crt
ssh opencash 'echo | openssl s_client -connect 10.0.0.3:8200 -tls1_3 -groups X25519MLKEM768 -verify_ip 10.0.0.3 \
  -CAfile /usr/local/share/ca-certificates/opencash-openbao-ca.crt 2>&1 | grep -E "Negotiated TLS1.3 group|Verify return code"'
```

The two fingerprints match, and the last command prints
`Negotiated TLS1.3 group: X25519MLKEM768` and `Verify return code: 0 (ok)`.

The restore test signs in to the OpenBao server as `restore-test`. Record its
host key on the app server and compare the fingerprints:

```sh
ssh opencash 'sudo ssh-keyscan -t ed25519 10.0.0.3 2>/dev/null | sudo tee /etc/opencash/backup/known_hosts >/dev/null
  sudo ssh-keygen -lf /etc/opencash/backup/known_hosts'
ssh opencash-openbao ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub
```

## 6. Alerts from the OpenBao server

The OpenBao server mails `ALERT_TO` through the Google Workspace relay, which
knows a server by its address. The owner adds `168.119.158.197` to the
relay's allow-list (Workspace Admin, Gmail, Routing, SMTP relay service)
before step 7. Then check that a mail arrives:

```sh
ssh opencash-openbao sudo systemctl start alert@relay-test.service
```

## 7. The owner initialises OpenBao

The owner runs this in their own terminal; nobody else sees its output:

```sh
ssh -t opencash-openbao sudo opencash-bao-init
```

It enables Transit, writes the three policies, makes the app's, the backup's
and the deletion's tokens into `/root/opencash-tokens.env` on the OpenBao
server, revokes the root token, and shows the recovery key and the unseal key
once. The owner stores both in their two password-manager places
(`docs/operations/openbao.md`, "The unseal key") and clears the screen. The
watch alerts on the root token's requests, so a mail from
`openbao-watch.service` follows within five minutes; that one is expected.

## 8. The app on the new OpenBao

Note the running version, stop the app and everything that uses OpenBao,
hand the tokens to the app server without printing them, and remove the
file:

```sh
version="$(curl -fsS https://opencash.nl/api/version | jq -r .version)"
ssh opencash sudo systemctl stop opencash-web opencash-queue opencash-schedule.timer opencash-schedule \
  backup.timer key-deletion.timer restore-test.timer
ssh opencash-openbao sudo cat /root/opencash-tokens.env | ssh opencash sudo opencash-bao-tokens
ssh opencash-openbao sudo shred -u /root/opencash-tokens.env
ssh opencash 'sudo sed -i "s|^OPENBAO_ADDR=.*|OPENBAO_ADDR=https://10.0.0.3:8200|" /etc/opencash/app.env
  sudo grep -h "^OPENBAO_ADDR=\|^BAO_ADDR=" /etc/opencash/app.env /etc/opencash/backup/backup.env'
```

Rebuild the production database, as a release does until the first
vereniging (`.claude/memory/migrations-rewritten-until-first-vereniging.md`):
the old one stays as `opencash_before_367` until the app works, and a fresh
empty one takes its name.

```sh
ssh opencash 'sudo runuser -u postgres -- psql -X -q -v ON_ERROR_STOP=1' <<'SQL'
SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = 'opencash';
ALTER DATABASE opencash RENAME TO opencash_before_367;
CREATE DATABASE opencash OWNER opencash_owner;
REVOKE ALL ON DATABASE opencash FROM PUBLIC;
GRANT CONNECT ON DATABASE opencash TO opencash, opencash_admin, opencash_rekey;
SQL
```

Run Deploy (Actions, Deploy, Run workflow) with the running version; the
owner approves it for the environment `production`. Its migrate step builds
the schema in the empty database and the script starts the SSR server, the
web server and the queue worker:

```sh
gh workflow run deploy.yml -f version="v$version"
```

Then start the rest and check:

```sh
ssh opencash 'set -e; sudo systemctl start opencash-schedule.timer backup.timer key-deletion.timer restore-test.timer
  sudo systemctl enable --now backup-new-key.timer
  sudo journalctl -u opencash-web --since "-10 min" | grep -ci openbao || true'
```

Sign up a test vereniging on `https://opencash.nl` and sign in: the signup
makes its Transit key, the sign-in the `sign-in-lookup` key. Within five
minutes `backup-new-key.timer` starts a backup because of them. Then:

```sh
ssh opencash 'set -e; sudo systemctl start backup.service; sudo journalctl -u backup.service -n 5 --no-pager
  sudo bash -c "set -a; . /etc/opencash/backup/backup.env; set +a; aws s3 ls s3://opencash-backups/opencash/ | tail -n 1"
  sudo systemctl start restore-test.service; sudo journalctl -u restore-test.service -n 8 --no-pager'
```

The restore test ends with `restored and checked`. Remove the test
vereniging afterwards, or keep it until the first real one signs up.

## 9. OpenBao off the app server

When the app works on the new OpenBao, remove the old one, its unseal key and
its files. No snapshot of it is kept for a restore: production held no
vereniging. The owner destroys the offline copies of the old unseal key and
recovery key once the last backup made with them leaves the bucket, 35 days
after this step.

```sh
ssh opencash 'set -e
  sudo systemctl disable --now openbao.service openbao-watch.timer openbao-snapshot.path
  sudo shred -u /etc/openbao/unseal/unseal-1.key
  sudo apt-get purge -y openbao
  sudo rm -r /etc/openbao /var/lib/openbao /var/log/openbao /var/lib/openbao-watch /etc/opencash/openbao \
    /etc/systemd/system/openbao.service.d
  sudo rm /etc/systemd/system/openbao-snapshot.path /etc/systemd/system/openbao-watch.service \
    /etc/systemd/system/openbao-watch.timer /usr/local/sbin/opencash-bao-watch /usr/local/sbin/opencash-bao-root \
    /etc/profile.d/openbao.sh /etc/logrotate.d/openbao
  sudo systemctl daemon-reload
  ! id openbao 2>/dev/null || sudo userdel openbao'
hcloud server add-label --overwrite OpenCash role=app-db
```

Remove the old database once the app works:
`ssh opencash sudo runuser -u postgres -- dropdb opencash_before_367`. The
documents bucket may still hold files encrypted under the old keys; no
database row points at them any more, and they can be removed.

## 10. Record it

Comment on #367 with the date, the checks of steps 4, 5 and 8, and close
it.
