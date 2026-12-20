// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT
// Writes the link previews of opencash.nl, public/og/opencash-<locale>.png at 1200 x 630 px, from
// the light lockup in assets/brand/, the brand colours of assets/brand/tokens.css, Plus Jakarta Sans
// and the home page's title and motto in lang/<locale>/site.json. Rerun it after one of them changes.
//
// Usage: node scripts/brand/share-images.mjs   (after npm ci; uses the Playwright Chromium)
import { mkdirSync, readFileSync } from 'node:fs';
import path from 'node:path';

import { chromium } from '@playwright/test';

const root = path.resolve(import.meta.dirname, '../..');
const lockup = readFileSync(path.join(root, 'assets/brand/opencash-lockup-light.svg'), 'utf8');
// A data URL, because a page from setContent may not load a file: URL.
const font = readFileSync(
    path.join(
        root,
        'node_modules/@fontsource-variable/plus-jakarta-sans/files/plus-jakarta-sans-latin-wght-normal.woff2',
    ),
).toString('base64');
const escape = (text) => text.replace(/[&<>]/g, (character) => `&#${character.charCodeAt(0)};`);

mkdirSync(path.join(root, 'public/og'), { recursive: true });
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } });
for (const locale of ['nl', 'en']) {
    const { home } = JSON.parse(readFileSync(path.join(root, `lang/${locale}/site.json`), 'utf8'));
    // "OpenCash: gratis boekhouding voor verenigingen" and the motto, the last sentence of the description.
    const claim = home.title.replace(/^OpenCash: /, '');
    const motto = home.description.split('. ').at(-1);
    await page.setContent(`<!DOCTYPE html>
<style>
    @font-face { font-family: 'Plus Jakarta Sans'; src: url(data:font/woff2;base64,${font}) format('woff2'); font-weight: 200 800; }
    body { margin: 0; width: 1200px; height: 630px; box-sizing: border-box; padding: 96px 104px;
        display: flex; flex-direction: column; justify-content: space-between;
        background: #eceffa; color: #0a1033; font-family: 'Plus Jakarta Sans'; }
    svg { width: 436px; height: 112px; }
    h1 { margin: 0; font-size: 72px; font-weight: 800; letter-spacing: -0.035em; line-height: 1.05; max-width: 960px; }
    h1::first-letter { text-transform: uppercase; }
    p { margin: 24px 0 0; font-size: 36px; font-weight: 600; color: #1838f0; }
</style>
${lockup.replace(/<!--[\s\S]*?-->/g, '')}
<div><h1>${escape(claim)}</h1><p>${escape(motto)}</p></div>`);
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: path.join(root, `public/og/opencash-${locale}.png`) });
}
await browser.close();
