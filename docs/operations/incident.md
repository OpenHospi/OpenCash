<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Security incident: the technical runbook

This is the server side of `docs/legal/procedure-datalekken.md`. The
procedure says who decides and who is told; this page says what the person
with root on the servers does. Write every step you take, with its time,
into the incident record the procedure opens.

## 1. Keep the traces

Before you change anything, copy what would otherwise rotate away into a
folder only root can read, for example `/root/incident-<date>/`, on each
server:

- **The app server:** the nginx access and error logs, kept 14 days
  (`/etc/logrotate.d/nginx`), and the journal of every OpenCash unit:
  `journalctl -u 'opencash-*' -u backup.service -u key-deletion.service --since <date>`.
- **The OpenBao server:** the journal of `openbao.service`, and the OpenBao
  audit log `/var/log/openbao/audit.log`, kept 90 days
  (`/etc/logrotate.d/openbao`), in which values are HMAC'd.
- **The database:** the admin audit chain (`docs/ARCHITECTURE.md` 4.1).

Copy nothing of a vereniging's books there. Start no deletion of any
vereniging the incident may touch (`docs/legal/procedure-vorderingen.md`,
section 1, applies the same way).

## 2. Stop it

Pick what fits; each links to the runbook that describes it.

| What leaked or may have | Step |
|---|---|
| An admin's Google account | Suspend the account in the stichting's Google Workspace and sign it out of every session there. Admin sessions in OpenCash are short (`docs/ARCHITECTURE.md` 4.4), and the admin audit chain shows what the account did. |
| The app's OpenBao token | Write a new token with the `opencash-app` policy and revoke the old one (`docs/operations/openbao.md`, "The app's token"). |
| The backup's OpenBao token or the backup passphrase | Replace it; `deploy/hetzner/README.md`, "Secrets and where they live", says where it lives. |
| A vereniging's data key, or its ciphertext together with the means to unwrap it | `keys:replace <vereniging>` (`docs/operations/openbao.md`, "Rotating a vereniging's keys"). |
| The app server | Stop the services and the daily deletion (`systemctl stop opencash-web opencash-queue opencash-congressus opencash-schedule.timer opencash-schedule key-deletion.timer`), and build a new server from a backup (`deploy/hetzner/README.md`, "Restore"). |
| The OpenBao server | Restore it on a new server (`docs/operations/openbao.md`, "Restore runbook"). The unseal key never comes from a backup (`docs/operations/openbao.md`, "The unseal key"). |
| A database password or the TLS key | Replace it; `deploy/hetzner/README.md`, "Secrets and where they live", says where it lives. |

## 3. Check what changed

- Run `audit:verify <vereniging>` for each vereniging the incident may
  touch, as the app's user, the way the restore step runs a command
  (`deploy/hetzner/README.md`, "Restore"). A broken chain names the first
  record that does not match.
- The monthly restore test checks that every journal entry balances
  (`opencash-restore-test`); run it now on the newest backup with
  `systemctl start restore-test.service`.

## 4. A notice from a sub-processor

Hetzner, Google and Sentry send a breach notice to the stichting's
notification address (Google Cloud Data Processing Addendum 7.2 and 13;
Sentry DPA 5.1.0, §4.2). Forward it to <privacy@opencash.nl> at once; the
24 hours of the procedure start when the stichting reads it.

## 5. After

Write what you did and what you found into the incident record, then file
an issue for each change the incident shows is needed.
