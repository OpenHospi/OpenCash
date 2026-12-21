<!-- SPDX-FileCopyrightText: OpenHospi -->
<!-- SPDX-License-Identifier: MIT -->

# OpenCash brand assets (v0)

Brand direction **"B · Euro"**, chosen on 2026-12-14. This is version 0: the
shapes and colours below are settled, and the assets will be refined (optical
kerning of the wordmark, small-size hinting of the icon, raster exports).

## The mark

An open ring that reads as an O, a C and the euro sign, with two bars through
its opening. On a 48 x 48 grid:

```svg
<path d="M35.5 14.4A15 15 0 1 0 35.5 33.6" fill="none" stroke="PRIMARY" stroke-width="8" stroke-linecap="round"/>
<rect x="3" y="18" width="23" height="4.5" rx="2.25" fill="ACCENT"/>
<rect x="3" y="25.5" width="23" height="4.5" rx="2.25" fill="ACCENT"/>
```

## The wordmark

"OpenCash" in Plus Jakarta Sans ExtraBold (weight 800) at -0.035em tracking.
In the SVG files the wordmark is outlined to paths, so it renders the same
without the font installed. The outlines were drawn with fontTools from
`PlusJakartaSans-ExtraBold.ttf` of
[tokotype/PlusJakartaSans](https://github.com/tokotype/PlusJakartaSans) at
commit `18d1cd2f7ea10481919d2f05c1f7064b7307fc26` (SHA-256
`7d60d21b5dec501c77437e80aabd539f1d7a7b0ac7d4ada361d4d42abc7c55ea`), without
the font's kerning. The font is under the SIL Open Font License 1.1.

The Regular and Bold faces from the same commit are in [`fonts/`](fonts/),
fetched by `scripts/vendor/plus-jakarta-sans.sh` with `OFL.txt`; OpenCash
embeds them in every PDF it writes, the legal texts and the reports (`src/pdf.rs`).

## Colours

| Token | Light | Dark | Rule |
|---|---|---|---|
| Primary (cobalt) | `#1838F0` | `#7C93FF` | White text on light primary; ink text on dark primary. |
| Accent (coral) | `#FF6B4A` | `#FF6B4A` | Fill only, never text on white; ink text on it. |
| Ink | `#0A1033` | — | Text on light grounds. |
| Ground | `#ECEFFA` | `#070B24` | Page background and the sidebar. |
| Surface | `#F7F8FD` | `#111838` | Cards, panels and fields. |

[`tokens.css`](tokens.css) holds them as CSS custom properties for both
themes.

On 2026-12-16 the owner softened the light theme, because pure white hurt the
eyes: the ground went from `#F4F6FF` to `#ECEFFA` and the surface from
`#FFFFFF` to `#F7F8FD`. Ink on them stays above 16:1, and the dark theme is
unchanged.

## Files

| File | Use |
|---|---|
| [`opencash-mark.svg`](opencash-mark.svg) | The mark alone; adapts to light and dark through `prefers-color-scheme`. |
| [`opencash-lockup-light.svg`](opencash-lockup-light.svg) | Mark and wordmark on a light ground: cobalt ring, coral bars, ink wordmark. |
| [`opencash-lockup-dark.svg`](opencash-lockup-dark.svg) | On a dark ground: `#7C93FF` ring, coral bars, white wordmark. |
| [`opencash-lockup-auto.svg`](opencash-lockup-auto.svg) | One file for both themes, through `prefers-color-scheme`. |
| [`opencash-icon.svg`](opencash-icon.svg) | App icon: cobalt rounded square (rx 22%), white ring, coral bars. |
| [`favicon.svg`](favicon.svg) | The app icon as a favicon. `scripts/brand/favicons.sh` writes `public/favicon.svg`, `public/favicon.ico` (16, 32 and 48 px) and `public/apple-touch-icon.png` (180 px) from it; rerun it after a change. |
| `public/mail/opencash-lockup.png` | The light lockup 64 px tall for the e-mail header, written by the same script; Gmail and Outlook show no SVG. |
| [`tokens.css`](tokens.css) | The colours as CSS custom properties. |

The root README shows the light and dark lockups through a `<picture>`
element, at width 290.
