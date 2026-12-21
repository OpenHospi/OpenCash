// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

// Takes the screenshots of the public site from the fixture pages of the synthetic vereniging, in
// light and dark, as WebP under resources/images/site/. Run it against a server of the e2e build:
// `node scripts/site/screenshots.mjs http://localhost:8123`; cwebp must be on the PATH.

import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

import { chromium } from '@playwright/test';

const base = process.argv[2];
if (!base) {
    throw new Error('usage: node scripts/site/screenshots.mjs <server url>');
}

const desktop = { width: 1440, height: 900 };
// A screen of a feature shows on a panel at half size or less, so it is taken narrower and with the
// sidebar folded to its icons, which leaves the screen itself larger.
const feature = { width: 1280, height: 800 };
const phone = { width: 390, height: 640 };
const small = 720;
const screens = [
    { name: 'overzicht', path: '/_fixtures/home', size: desktop },
    { name: 'boeken', fold: true, path: '/_fixtures/boekingen/nieuw?soort=uit&document=d1&state=split', size: feature },
    { name: 'begroting', fold: true, path: '/_fixtures/instellingen/begroting', size: feature },
    { name: 'declaraties', fold: true, path: '/_fixtures/declaraties/beoordelen', size: feature },
    { name: 'rapport', fold: true, path: '/_fixtures/rapporten/kostenplaatsen', size: feature },
    { name: 'gebruikers', fold: true, path: '/_fixtures/instellingen/gebruikers', size: feature },
    { name: 'documenten', fold: true, path: '/_fixtures/documenten', size: feature },
    { name: 'te-verwerken', fold: true, path: '/_fixtures/te-verwerken', size: feature },
    { name: 'koppelingen', fold: true, path: '/_fixtures/instellingen/koppelingen?state=gekoppeld', size: feature },
    { name: 'declaraties-telefoon', path: '/_fixtures/declaraties', size: phone },
];

const out = path.resolve('resources/images/site');
const scratch = mkdtempSync(path.join(tmpdir(), 'opencash-site-'));
const browser = await chromium.launch();
try {
    for (const colorScheme of ['light', 'dark']) {
        for (const { name, path: route, size, fold } of screens) {
            const page = await browser.newPage({ viewport: size, colorScheme, deviceScaleFactor: 1 });
            await page.goto(base + route);
            await page.waitForLoadState('networkidle');
            // The fixture pages' own link to the component gallery is no part of the app.
            await page
                .locator('[data-sidebar=group]')
                .filter({ has: page.getByText('Voorbeeld', { exact: true }) })
                .evaluateAll((groups) => groups.forEach((group) => group.remove()));
            if (fold) {
                await page.locator('[data-sidebar=trigger]').click();
                await page.waitForTimeout(500);
            }
            const png = path.join(scratch, `${name}-${colorScheme}.png`);
            await page.screenshot({ path: png, animations: 'disabled' });
            execFileSync('cwebp', ['-quiet', '-q', '82', png, '-o', path.join(out, `${name}-${colorScheme}.webp`)]);
            // A phone downloads a version 720 px wide (the `srcset` of components/site.tsx).
            if (size.width > small) {
                const smaller = path.join(out, `${name}-${colorScheme}-${small}.webp`);
                execFileSync('cwebp', ['-quiet', '-q', '82', '-resize', `${small}`, '0', png, '-o', smaller]);
            }
            await page.close();
        }
    }
} finally {
    await browser.close();
    rmSync(scratch, { recursive: true });
}
