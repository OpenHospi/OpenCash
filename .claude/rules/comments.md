---
paths:
  - "src/**"
  - "tests/**"
  - "database/**"
  - "resources/**"
  - "scripts/**"
  - ".claude/hooks/**"
  - "*.config.ts"
  - "build.rs"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

# Comments and documentation

The authorities are the Rust API Guidelines on documentation
(<https://rust-lang.github.io/api-guidelines/documentation.html>), TSDoc
(<https://tsdoc.org/>) and the Google style guide on comments
(<https://developers.google.com/style/api-reference-comments>). The
framework's own rule agrees: comments sparingly, only for a non-obvious why.

## A comment earns its lines

Code says what; a comment exists only for what the code cannot show: the
citation of the rule or law, the non-obvious why, the constraint. Most items
need one summary line or nothing (`lean-comments-no-history.md`).

| Content | Home |
|---|---|
| Decisions, trade-offs, history | the PR or the issue |
| Architecture | `docs/ARCHITECTURE.md` |
| The contract of a public item | its doc comment |

**No change narration** ("previously", "now correctly", "after the
refactor"). When code changes, its comment is rewritten whole to describe
the code as it is.

## The SPDX header

Every hand-written file in a format that takes a comment opens with the two
SPDX lines, after a shebang, a doctype or front matter only:

```rust
// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only
```

Markdown carries them as HTML comments (`<!-- … -->`) after any front
matter; shell, TOML and YAML as `#` comments. JSON files, lockfiles,
generated files, vendored files and changelog fragments carry none. Files
the scaffold generated and nobody has edited yet get the header with their
first hand edit.

## Budgets

- `// NOTE:` is a citation plus one sentence, at most 3 lines.
- A plain `//` comment run is at most 8 lines; longer prose is a doc comment
  or a PR.
- Block comments (`/* … */`) are banned except JSX's `{/* … */}`.

## Doc comments

- Document every public item of `src/` (`///`, `//!` for a module) and
  every exported TypeScript function and type (`/** … */`).
- The summary line is one sentence in the third person present ("Returns
  the balance of an account on a date."), then a blank line before detail.
- `# Errors` names when a function returns an error; `# Panics` exists only
  for startup code.
- Cite durable references only: a law article, a Belastingdienst
  publication, an RFC or FIPS section, an ASVS id, the official docs of a
  pinned crate or package. Never an internal Markdown file as the authority.

## Annotation vocabulary (the only markers)

- `// TODO(#N): <what is missing>`, always with its issue.
- `// NOTE: <citation + one sentence>`, or the flag "no specification
  governs this: our own design".
- No `FIXME`, `HACK`, `XXX` or `WIP`.
