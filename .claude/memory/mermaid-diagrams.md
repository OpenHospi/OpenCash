---
name: mermaid-diagrams
description: Every diagram is a mermaid block with an accTitle, never ASCII art; render each fence before a pull request
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

Every diagram in the repository (`docs/`, READMEs, `.claude/` pages) is a
mermaid fence: `flowchart` for components, `sequenceDiagram` for a flow,
`stateDiagram-v2` for states. Terminal output and trees stay `text`.

**Why:** the owner: "ASCII diagrams aren't readable".

**How to apply:** the docs-site build draws every fence of a published page
as an inline SVG and fails on one that does not parse (`flowchart`,
`sequenceDiagram` and `stateDiagram-v2` are loaded); render a fence on an
unpublished page with
`npx -y -p @mermaid-js/mermaid-cli mmdc -i x.mmd -o x.svg`. Use `<br/>` for
line breaks and quote labels with parentheses or colons. Every fence opens with
an `accTitle:` line, its accessible name (WCAG 2.2 1.1.1, #1240); the build
refuses a fence without one.
