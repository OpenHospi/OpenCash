---
name: mermaid-diagrams
description: Every diagram is a mermaid block, never ASCII art; render each fence before a pull request
metadata:
  type: feedback
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

Every diagram in the repository (`docs/`, READMEs, `.claude/` pages) is a
mermaid fence: `flowchart` for components, `sequenceDiagram` for a flow,
`stateDiagram-v2` for states. Terminal output and trees stay `text`.

**Why:** the owner: "ASCII diagrams aren't readable".

**How to apply:** render each fence before the PR
(`npx -y -p @mermaid-js/mermaid-cli mmdc -i x.mmd -o x.svg`); use `<br/>`
for line breaks and quote labels with parentheses or colons.
