---
name: mcp-server
description: OpenCash gets an MCP server over OAuth 2.1 (never an API key), off by default, switched per vereniging by the penningmeester alone; clients post directly within the user's role; refresh 14 days idle and 90 days absolute; ASVS L2 deviation for DPoP and PAR (owner 2026-12-20)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

OpenCash offers an MCP server at `https://opencash.nl/mcp` through which
Claude or another MCP client does nearly all of the bookkeeping its user may
do in the app. It signs in with OAuth 2.1, OpenCash being its own
authorization server; never with an API key. The decisions:

- The "MCP-koppeling" is off by default and only the penningmeester
  switches it, per vereniging only; the bestuur gets a mail on every change
  and not on each new connection. Off revokes every token at once.
- Every role may connect, each within its own rights; a token never exceeds
  the user's role at the time of the call.
- A client posts bookings directly within the booking right, shown as
  `via <client>` on the entry and in the audit log; it may approve or reject
  declaraties for the penningmeester (never one's own) and never touches
  payment files.
- Refresh tokens: 14 days idle, 90 days absolute, then consent again.
- ASVS 5.0 Level 2 for sender-constrained tokens and PAR, a recorded
  deviation, re-checked at each MCP revision; 60-second codes, `iss` and
  exact redirects stay.

**Why:** owner request and decisions, 2026-12-20 (#1135).

**How to apply:** `docs/ARCHITECTURE.md` 4.15 and
`docs/research/mcp-server.md`; the build is the sub-issues of #1135 in the
order of section 10 of the research doc. Related:
[[sign-in-email-first]], [[member-single-factor-scope]],
[[people-decide-opencash-reminds]], [[admin-never-reads-ledger]].
