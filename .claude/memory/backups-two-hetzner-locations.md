---
name: backups-two-hetzner-locations
description: Encrypted database backups go to two Hetzner locations, Germany and Helsinki (Finland); retention follows the 7-year bewaarplicht (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

OpenCash's database backups are encrypted and kept in two Hetzner locations:
Germany and Helsinki (Finland). The administration is kept for the period of
the bewaarplicht (BW 2:10 lid 3, AWR art. 52 lid 4: 7 years; Wet OB 1968
art. 34a: 9 years after first use for real estate; the term starts when a
record stops being current).

**Why:** owner, 2026-12-14. Two locations of one EU provider keep a backup
when one data centre fails, without a second provider.

**How to apply:** a backup holds tenant data only as ciphertext under the
per-vereniging keys ([[tenant-key-model-option-b]]); the backup keys are not
the tenant keys. Test a restore before relying on it. The text of the
verwerkersovereenkomst with the verenigingen is still open. Related:
[[hosting-hetzner-eu]].
