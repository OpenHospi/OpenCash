---
name: post-quantum-required
description: Post-quantum safety is a hard requirement: hybrid TLS X25519MLKEM768, AES-256-GCM at rest, ML-DSA (FIPS 204) signatures (owner 2026-12-14)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Post-quantum safety is a hard requirement: TLS 1.3 with the hybrid key
exchange X25519MLKEM768 in transit, AES-256-GCM at rest, ML-DSA (FIPS 204)
for any signature OpenCash makes. It makes none today: the audit log is
append-only without a hash chain ([[audit-log-append-only]]) and the export
carries checksums (owner, 2026-12-15, 2026-12-22).

**Why:** owner decision, 2026-12-14; "harvest now, decrypt later" threatens
bookkeeping that must stay confidential for years.

**How to apply:** `.claude/rules/post-quantum.md`. Never hand-roll a
primitive; prove the negotiated group in a test; never claim post-quantum
safety for a path no test shows.

**Exception (owner, 2026-12-16):** the PSD2 link to Ponto (Isabel) is out of scope. Isabel's API and authorization hosts offer only classical TLS (X25519), and the client certificate OpenCash presents to Isabel signs classically. The owner accepts both for this provider: "dan geen post quantum bij de PSD okay vergeet dat helemaal". Every other connection keeps the rule.
