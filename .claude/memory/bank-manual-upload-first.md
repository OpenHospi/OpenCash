---
name: bank-manual-upload-first
description: Bank data by manual statement upload from every bank that serves verenigingen, only the penningmeester imports, lines wait in a Te verwerken list; PSD2 is future work (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The application must first work on its own: bank transactions arrive through
a manual upload of the bank's statement file. The PSD2 connection (through a
licensed provider) comes later and is not built now.

**Why:** owner, 2026-12-14: "die bank koppeling staat voor in de toekomst ...
eerst moet de applicatie het zelf gewoon doen en de handmatige upload".

Every bank that offers an account to a vereniging and lets it export
transactions is supported, each with its own format built in Rust, only for
accounts in the vereniging's name (never a board member's private account),
and only against a published format description, never observed exports, so
no CSV. In scope: ABN AMRO, ING, Rabobank, de Volksbank, Triodos, bunq and
Qonto; the owner supplies the descriptions of sites that refuse automated
clients. Only the
vereniging's penningmeester imports and books bank statements. Imported lines
are not booked at import: they wait in a "Te verwerken" list with a proposed
booking, and a period closes only when the list is empty (docs/ARCHITECTURE.md
section 6).

**How to apply:** build the manual upload (camt.053 and MT940, with the bank profiles) as the bank import path.
The owner supplies reusable code from elsewhere when it fits; never name or
reference other private projects in this repository. Do not start PSD2 work.
Related: [[integrations]], [[reference-repositories]].
