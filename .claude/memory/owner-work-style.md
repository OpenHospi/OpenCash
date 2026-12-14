---
name: owner-work-style
description: Research first, evidence-based, from first principles; foundational decisions confirmed before code; defer nothing
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The owner decides foundational architecture from cited research, not
convention, and is sceptical of how others built this kind of software.

**Why:** the foundation is the part hardest to change later.

**How to apply:** for a foundational choice (the ledger model, key
management, the PSD2 aggregator), research properly and put evidence and a
recommendation before the owner before building. Do not scaffold code while
the design is open. Test the owner's intuitions against evidence and
reconcile. When the owner asks to pause at a boundary, finish up to it and
launch nothing past it.
