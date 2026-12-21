---
paths:
  - "resources/**"
  - "vite.config.ts"
  - "tsconfig.json"
  - "package.json"
  - "src/http/middleware/handle_inertia_requests.rs"
  - "assets/brand/**"
---

<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# Inertia, React and the UI

The frontend is Inertia v3 with React 19, strict TypeScript and Tailwind 4,
built and checked by Vite Plus (`vp`), installed with npm. The
`inertia-frontend` skill and the bundled `inertia.md`, `views.md` and
`head.md` docs are the framework authority; the Inertia, React and Tailwind
docs at the pinned versions are the library authority (the `context7` MCP
server helps you find them).

## Data and boundaries

- The server decides what a page may show. Page props come from the
  handler; a component never calls an API of its own to fetch tenant data
  the handler did not give it. Props carry only what the screen shows: no
  field the user may not see, no key, no token, no internal id of another
  tenant (`tenant-isolation-and-encryption.md`).
- Forms post through Inertia to a handler that validates with `Valid<T>`;
  the server's validation errors map to their field. Client-side checks are
  convenience, never the boundary.
- Amounts arrive as integer cents or a decimal string and are formatted for
  display only (`Intl.NumberFormat` in the active locale with
  `{ style: 'currency', currency: 'EUR' }`). The client never computes a balance, a VAT amount
  or a total that is stored; the server does (`reliability.md`).

## Components

The UI is shadcn/ui on Base UI (`components.json`, `ui-shadcn-base-ui.md`).
A screen uses a shadcn block or component first, added with
`npx shadcn@<version> add <name>` at the version of the "shadcn Tailwind
CSS" row of `docs/VERSIONS.md`; generated files change only to apply the
brand, the translations and these rules. `app.css` imports the vendored
`resources/css/vendor/shadcn/tailwind.css`, never the `shadcn` package,
which is not a dependency. Own code is the last resort.

An alert's action goes in `AlertAction`, beside the text on a wide screen
and below it on a phone. An alert that asks the reader to act uses the
`attention` variant (the primary tint), plain information `default`, an
error `destructive`; the text carries the meaning, never the colour alone.

## TypeScript

- `strict` stays on. No `any`, no non-null `!`, no cast that lies; `import
  type` for types. Page prop types mirror the handler's serialised props.
- `npm run types:check` and `npm run check` (`vp check`: format, lint with
  `denyWarnings`, type-aware lint) are the gate. A suppression has a written
  reason at the smallest scope; a config relaxation needs the owner.
- `package.json` carries an exact version or a caret range on one; the
  lockfile decides what is installed (`versions_guard.sh`).

## Language and copy

- The UI is Dutch and English (no German planned); code,
  identifiers and comments are English. Every user-facing string, the
  server's validation and error messages included, goes through translation:
  no hard-coded copy in a component or a handler. A new language is new
  translation files, never a change per screen.
- Each language keeps one term per concept in a glossary. Dutch uses the terms
  a penningmeester uses (grootboek, journaalpost, kostenplaats, subkostenplaats,
  declaratie, btw); English names the same concept once and keeps a Dutch
  legal term where no English one is exact (btw, kascommissie, aangifte).
- Error messages are specific and say what to fix ("Debet en credit
  verschillen € 12,50", never "Er ging iets mis"), in every language.
- The root document's `lang` follows the active language, and amounts and
  dates are formatted with that language's `Intl` locale.

## Brand

The brand is direction "B · Euro" (`brand-identity.md`).
`assets/brand/tokens.css` is the source of truth for colours; Tailwind theme
tokens derive from it, and components use the tokens, never a hex value.
Coral is a fill only, never text on white. OpenHospi's teal never appears.
Plus Jakarta Sans is the typeface. A new colour, logo variant or font is an
owner decision.

## Accessibility: WCAG 2.2 AA

- Keyboard operable with a visible focus that nothing hides; a skip link,
  landmarks, one `h1` and ordered headings; a title per page through the
  head metadata.
- Contrast 4.5:1 for text and 3:1 for controls; targets at least 24 by 24
  px; never colour alone (a negative amount, an over-budget kostenplaats or a
  failed import shows an icon or a sign and text as well).
- Every control has a label; errors are announced and tied to their field;
  a result of an action is announced through a live region.
- Tables of entries have real `<th>` headers and a caption; numbers are
  right-aligned with tabular figures.
- Reflow at 320 px without horizontal scrolling of the page (a wide ledger
  table scrolls in its own region).
- Every page has an automated axe check with the WCAG 2.2 A and AA tags in
  the end-to-end suite, and a known violation is fixed, never excluded
  (`testing.md`).

## Safety

- Untrusted text (a description, a counterparty name from a bank import, a
  member name from Congressus) is rendered as text. `dangerouslySetInnerHTML`
  is banned. A URL built from data has its scheme checked before it goes in
  an `href` or `src`.
- No secret in a `VITE_` variable; everything `VITE_` is public.

## Less text

A page shows its title, its controls and at most one short line (owner,
2026-12-16). An explanation that is really needed goes behind a shadcn
Tooltip or a small info icon. Error and status messages stay short
(`ui-less-text.md`).
