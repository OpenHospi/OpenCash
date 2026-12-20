<!-- This file describes third-party material held cache only; no copy of
     it is committed, and it keeps its upstream terms. -->

# Provenance: ISO 32000-1:2008, Adobe's copy (cache only)

Fetched by `scripts/vendor/iso-32000.sh` into the git-ignored
`.vendor-cache/iso-32000/`. **No copy may be committed**: this file is the only part of
the corpus in the tree, and `scripts/checks/versions.sh` fails when a copy
reaches it.

- Source: <https://opensource.adobe.com/dc-acrobat-sdk-docs/pdfstandards/PDF32000_2008.pdf>
- Edition: "PDF 32000-1:2008, First Edition 2008-7-1, Document management —
  Portable document format — Part 1: PDF 1.7". Its notice says: "The
  technical material is identical between this version and the ISO
  Standard; the page and sections numbers are also preserved."
- Fetched: 2026-12-19
- sha256: `9de0ca9e8570d6209e8bd48a355be8eb6ec376acfc3fc3ae97cd8730351417ff`
- Cached as: `.vendor-cache/iso-32000/PDF32000_2008.pdf`
- Licence: none granted. The copy's Copyright Notice says it "is being made
  available from the web site of Adobe Systems Incorporated ... under
  agreement with ISO", is "copyright by Adobe Systems Incorporated through
  an agreement with ISO who is the copyright owner", and "Requests for
  permission to reproduce this document for any purpose should be arranged
  with ISO." So cache only, by the rule of
  `.claude/rules/vendored-inputs.md`. Cite it as ISO 32000-1 with the
  section, table or algorithm.
- Why not ISO 32000-2: every PDF rule OpenCash relies on is in ISO
  32000-1; ISO 32000-2 is free only behind a registration whose terms
  forbid redistribution (#817).

## Refresh

1. Run `scripts/vendor/iso-32000.sh`; when it refuses, Adobe replaced the
   file. Read the change and its notice again.
2. Move the "ISO 32000-1 document" row of docs/VERSIONS.md to the new sha256, re-run, and
   run `scripts/checks/versions.sh`.
