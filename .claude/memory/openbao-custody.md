---
name: openbao-custody
description: OpenBao unseals with Shamir 2-of-3 on hardware OpenPGP tokens (key-service operator, a stichting bestuurslid, a third trusted person; never the deployer), 3-node Raft cluster over two locations; ASVS 13.3.1 and 13.3.3 level 3 deviations recorded, HSM route open in #96 (owner 2026-12-15)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenBao is unsealed with Shamir 2-of-3. Each share is encrypted to the
OpenPGP key on a holder's hardware token. Holders: the key-service operator,
a bestuurslid of Stichting OpenHospi and a third trusted person. The
deployer holds no share. It runs as a 3-node Raft cluster over the two
Hetzner locations, with a written and rehearsed unseal runbook.

**Why:** owner, 2026-12-15. Five holders is unrealistic for a small team,
and Hetzner sells no HSM. ASVS 5.0 13.3.1 and 13.3.3 at level 3 are not met;
the deviations are in `docs/ARCHITECTURE.md` section 6.

**How to apply:** a restarted node needs two holders, and Raft needs two of
three nodes up, so never restart two at once and plan for the loss of the
location that holds two. The HSM route is the owner's decision (#96).
Related: [[tenant-key-model-option-b]], [[backups-two-hetzner-locations]].
