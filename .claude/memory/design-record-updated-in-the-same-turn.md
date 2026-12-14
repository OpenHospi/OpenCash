---
name: design-record-updated-in-the-same-turn
description: A decision that changes a design is written into docs/ARCHITECTURE.md, the issue and every affected issue in the same turn it is made
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

A design-changing decision (an owner answer to an open question, a review
finding that changes a shape, a rename) is applied in one turn to the
sections of `docs/ARCHITECTURE.md` it touches, the issue that carries the
design, every sub-issue whose contract it changes, and memory when it is a
standing rule.

**Why:** the owner: "all the issues and all the decisions are kept up to
date", otherwise "things get old and then it's getting legacy".

**How to apply:** when the checkout is busy, update the issues through `gh`
at once and the document in the next free window.
