---
name: ui-shadcn-base-ui
description: The UI is built on shadcn/ui with Base UI primitives, the app shell from shadcn's sidebar block, components added with npx shadcn add, themed with assets/brand/tokens.css (owner 2026-12-16)
metadata:
  type: project
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: AGPL-3.0-only -->

The UI is built on shadcn/ui with Base UI as its primitive library
(`components.json` style `base-vega`, the classic shadcn/ui look). The owner chose it on 2026-12-16 after
seeing screenshots of hand-styled components and finding them plain.

- The app shell is shadcn's block `sidebar-07` (a sidebar that collapses to
  icons), set as Inertia's default layout. The sign-in page follows
  `login-03`, the home page `dashboard-01`.
- Every component comes in through `npx shadcn add <name>`, never copied by
  hand. Generated files under `resources/js/components/ui/` change only to
  apply the brand and the project's rules (translations, accessibility).
- The theme maps shadcn's variables onto `assets/brand/tokens.css`, light and
  dark; no other colour enters.
- Own code only where shadcn has no part: the amount input (whole cents) and
  the account search composition.

**Why:** a familiar, finished look for little own code. Base UI stays the
primitive layer, as decided for #133.

**How to apply:** for a new screen, look for a shadcn block or component
first and add it with the CLI; theme, translate and test it; write own code
last.
