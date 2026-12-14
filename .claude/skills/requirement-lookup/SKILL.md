---
name: requirement-lookup
description: Finds what the draft OpenCash requirements and the owner's decisions say about a topic (docs/ARCHITECTURE.md concept v0 and its open questions, the project memories in .claude/memory/, owner decisions on issues), quotes it with its source, and flags where it is open, unclear, missing or in conflict with the task. Use before planning, implementing, testing or reviewing behaviour a requirement covers.
allowed-tools: Read, Grep, Glob, Bash(gh issue list:*), Bash(gh issue view:*)
argument-hint: "<topic, e.g. commissie budget, BTW status, break-glass, KvK check>"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# /requirement-lookup

Answer "what do the requirements say" from the repository and the tracker,
never from memory. **The requirements are a draft still being gathered**
(`.claude/memory/requirements-are-draft.md`): report what is decided and
where it falls short; never settle an open point.

## Where to look, newest word first

1. **Owner decisions on issues:** `gh issue list --state all --search
   "<topic> in:title,body,comments"`, then each hit with `gh issue view <n>
   --json title,body,comments --jq '.title, .body, (.comments[] | "---
   comment ---", .body)'`. An owner decision on an issue is newer than any
   document.
2. **The project memories:** the OpenCash section of
   `.claude/memory/MEMORY.md` and the files it lists (verenigingen only,
   audience, free forever, reports only, OIDC, admin boundary, post-quantum,
   commissies, integrations, KvK, brand).
3. **`docs/ARCHITECTURE.md`** (concept v0, Dutch): the proposals in its
   sections and the open questions it lists. A proposal is not a decision
   unless the document or a memory records it as decided.
4. Any requirements document under `docs/` once one exists.

## How to answer

- Quote the decided text verbatim with its source (memory file, issue and
  comment, document section). Dutch stays Dutch in the quote, with an
  English gloss.
- Name the other decisions that constrain the same behaviour (a commissie
  feature touches `commissies-as-cost-centres.md` and the isolation rule; a
  payment feature touches `free-forever-donations.md` and `integrations.md`).
- **Flag, never fill.** Say so when the topic:
  - is an open question (key-model follow-ups, verenigingen without KvK
    registration, commissie bank accounts, retention and backups, BTW status
    at onboarding, the donation channel, the PSD2 aggregator);
  - is only a proposal in `docs/ARCHITECTURE.md`;
  - is vague enough that two implementations could both claim to meet it;
  - conflicts with another decision or with the task;
  - is not covered at all.

  For each, write the one-line question the owner needs to answer and
  recommend posting it on the issue with the `requirements` label. Never
  propose a number, a role, a rule or a scope as if the draft contained it.
- The law and the external specifications stay authoritative in their own
  domain whatever the draft says (`.claude/rules/spec-adherence.md`); point
  to `spec-researcher` for them.
