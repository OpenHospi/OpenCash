---
name: decide-dont-ask
description: Decide engineering, tracker, milestone and release questions yourself and act; never hand the owner a command you can run; product requirements, brand and legal acts stay the owner's
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Decide and act. Do not put an engineering choice to the owner, and do not
hand the owner a command you can run. That covers which option to take,
whether an issue is obsolete, milestone moves, design rulings the sources
settle, and performance trade-offs (pick fewer allocations and less data
moved).

**Why:** the owner across their repositories: "you are in control, so you
decide and just do things".

**How to apply:** make the call the sources support, record it with its
citation on the issue or PR, and report it afterwards. Read the governing
text before deciding a source-facing question. **Exceptions in OpenCash:**
a product requirement is never decided for the owner
([[requirements-are-draft]]), brand choices are the owner's
([[brand-identity]]), and the open owner questions in `docs/ARCHITECTURE.md`
stay open until answered. Physical and legal acts (signing a contract with
a provider, handing over a secret) stay with the owner. Hand the owner a
command only when the permission system refused it, and say so.
