---
name: bank-manual-upload-first
description: Bank data by manual statement upload from every bank that serves verenigingen, camt.053 for every bank that publishes a description, bunq and Qonto on hold; only the penningmeester imports, lines wait in a Te verwerken list; PSD2 follows through Ponto Connect, paid by the vereniging (owner 2026-12-14, 2026-12-15, 2026-12-16, 2026-12-20)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

The application must first work on its own: bank transactions arrive through
a manual upload of the bank's statement file. The PSD2 link through Ponto
Connect (#181) is built next to it, and the upload stays the path that always
works.

**Why:** owner, 2026-12-14: "die bank koppeling staat voor in de toekomst ...
eerst moet de applicatie het zelf gewoon doen en de handmatige upload".

Every bank that offers an account to a vereniging and lets it export
transactions is supported, each with its own format built in Rust, only for
accounts in the vereniging's name (never a board member's private account),
and only against a published format description, never observed exports, so
no CSV. In scope: ABN AMRO, ING, Rabobank, de Volksbank and Triodos; the owner
supplies the descriptions of sites that refuse automated clients. bunq
(MT940) and Qonto publish no description, so both are on hold with no
milestone until one is public (owner, 2026-12-20, #41, #48). Only the
vereniging's penningmeester imports and books bank statements. Imported lines
are not booked at import: they wait in a "Te verwerken" list with a proposed
booking, and a period closes only when the list is empty (docs/ARCHITECTURE.md
section 6).

**How to apply:** build the manual upload as the bank import path:
camt.053 for every bank (owner, 2026-12-15; the earlier go-ahead for ABN
AMRO and Triodos MT940 profiles is withdrawn); no MT940 reader is built. The penningmeester declares an account is the
vereniging's, each statement is checked against the vereniging's accounts,
and a statement without an IBAN is refused with instructions.
The owner supplies reusable code from elsewhere when it fits; never name or
reference other private projects in this repository. The manual upload is
built; the Ponto link is built next to it (`docs/ARCHITECTURE.md` 5.2).
Related: [[integrations]], [[reference-repositories]].

**PSD2 provider (owner, 2026-12-16):** Ponto Connect (Isabel NV). Each vereniging contracts with Ponto and pays Ponto itself; OpenCash pays nothing for the bank link and needs no DNB licence (`docs/research/psd2-providers.md`, `docs/research/ponto-integration.md`). There is no post-quantum requirement on the Ponto link (owner, 2026-12-16; [[post-quantum-required]]). The manual upload stays as the path that always works.
