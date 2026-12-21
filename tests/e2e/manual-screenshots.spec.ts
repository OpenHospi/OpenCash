// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { createHash } from 'node:crypto';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';

import { expect, type Page, test } from './test';

import { chooseLanguage } from './language-menu';
import { authenticator, fullPage, invite } from './session';

/**
 * Writes the screenshots of the Handleiding (docs-site/handleiding/, Dutch UI) and the manual
 * (docs-site/en/manual/, English UI) to docs-site/public/screenshots/<nl|en>/<name>.webp, from the
 * fixture pages and, for the screens without one, a vereniging the console command makes. It runs
 * only when OPENCASH_MANUAL_SCREENSHOTS is set (`npm run screenshots:manual`).
 */

const desktop = { width: 1440, height: 900 };
const phone = { width: 390, height: 844 };
const folder = path.join(import.meta.dirname, '../../docs-site/public/screenshots');

/**
 * A screen of the manual: the file name, its fixture path, the sizes it is shown at (desktop by
 * default) and what to do on the page before the shot.
 */
const shots: {
    name: string;
    path: string;
    sizes?: ('desktop' | 'phone')[];
    act?: (page: Page) => Promise<void>;
    /** Shoots the window only, for an open popup that a taller window would close. */
    window?: boolean;
}[] = [
    { name: 'overzicht', path: '/_fixtures/home' },
    { name: 'overzicht-kascommissie', path: '/_fixtures/home?role=kascommissie' },
    { name: 'aanmelden', path: '/_fixtures/aanmelden?stap=1' },
    { name: 'nieuwe-boeking', path: '/_fixtures/boekingen/nieuw?soort=uit&state=split' },
    { name: 'boeken-vanuit-document', path: '/_fixtures/boekingen/nieuw?soort=uit&document=d1&state=split' },
    { name: 'corrigeren', path: '/_fixtures/boekingen/nieuw?correctie=2026-0021' },
    { name: 'boeking-correctie', path: '/_fixtures/boekingen/2026-0025' },
    { name: 'te-verwerken', path: '/_fixtures/te-verwerken' },
    { name: 'bankrekeningen', path: '/_fixtures/instellingen/rekeningen' },
    { name: 'documenten', path: '/_fixtures/documenten' },
    { name: 'kas', path: '/_fixtures/kas' },
    { name: 'declaraties-indienen', path: '/_fixtures/declaraties?role=declaratieIndiener', sizes: ['phone'] },
    { name: 'declaraties-beoordelen', path: '/_fixtures/declaraties/beoordelen' },
    { name: 'declaraties-goedkeuren', path: '/_fixtures/declaraties/beoordelen?state=goedkeuren' },
    {
        name: 'declaraties-afwijzen',
        path: '/_fixtures/declaraties/beoordelen?state=afwijzen',
        // The reason field takes focus after the page draws.
        act: (page) => expect(page.locator('textarea')).toBeFocused(),
    },
    { name: 'betalingen-aan-personen', path: '/_fixtures/betalingen-aan-personen' },
    { name: 'relaties', path: '/_fixtures/relaties?openstaand[]=te-ontvangen' },
    { name: 'relatie', path: '/_fixtures/relaties/1?boekjaar=3' },
    { name: 'vaste-activa', path: '/_fixtures/vaste-activa' },
    { name: 'beginbalans', path: '/_fixtures/beginbalans?state=invoer' },
    { name: 'kostenplaatsen', path: '/_fixtures/instellingen/kostenplaatsen' },
    { name: 'begroting', path: '/_fixtures/instellingen/begroting' },
    { name: 'begroting-rapport', path: '/_fixtures/rapporten/kostenplaatsen' },
    { name: 'rekeningschema', path: '/_fixtures/rekeningschema' },
    {
        name: 'rekening-toevoegen',
        path: '/_fixtures/rekeningschema',
        window: true,
        act: async (page) => {
            await page.getByRole('button', { name: /^(Rekening toevoegen|Add account)$/ }).click();
            await page.getByRole('dialog').getByRole('combobox', { name: /^RGS/ }).fill('huur');
            await expect(page.getByRole('option').first()).toBeVisible();
        },
    },
    { name: 'boekjaren', path: '/_fixtures/instellingen/boekjaren' },
    { name: 'btw-instellingen', path: '/_fixtures/instellingen/btw' },
    { name: 'btw-overzicht', path: '/_fixtures/rapporten/btw' },
    { name: 'rapporten', path: '/_fixtures/rapporten/balans' },
    { name: 'alv-overzicht', path: '/_fixtures/rapporten/alv-overzicht' },
    { name: 'jaarafsluiting', path: '/_fixtures/jaarafsluiting' },
    { name: 'vereniging', path: '/_fixtures/instellingen/vereniging' },
    { name: 'gebruikers-en-rollen', path: '/_fixtures/instellingen/gebruikers' },
    { name: 'inloggen-instellen', path: '/_fixtures/instellingen/inloggen' },
    {
        name: 'inloggen-congressus-koppelen',
        path: '/_fixtures/instellingen/inloggen',
        act: (page) => page.getByRole('radio', { name: /Congressus/ }).click(),
    },
    { name: 'inloggen-congressus', path: '/_fixtures/instellingen/inloggen?state=congressus' },
    { name: 'inloggen-microsoft', path: '/_fixtures/instellingen/inloggen?state=microsoft' },
    { name: 'mollie-beginsaldo', path: '/_fixtures/instellingen/mollie?state=beginsaldo' },
    { name: 'mollie', path: '/_fixtures/instellingen/mollie?state=geboekt' },
    { name: 'ponto', path: '/_fixtures/instellingen/ponto' },
    { name: 'recommand', path: '/_fixtures/instellingen/recommand' },
    { name: 'congressus', path: '/_fixtures/instellingen/congressus' },
    { name: 'mcp-koppeling', path: '/_fixtures/instellingen/mcp' },
    { name: 'koppeling-toestaan', path: '/_fixtures/koppelen' },
    { name: 'export', path: '/_fixtures/instellingen/export' },
    { name: 'opzegging-intrekken', path: '/_fixtures/instellingen/export?state=alleen-lezen' },
    { name: 'profiel', path: '/_fixtures/account/profiel' },
    { name: 'passkeys', path: '/_fixtures/account/passkeys', sizes: ['desktop', 'phone'] },
    { name: 'sessies', path: '/_fixtures/account/sessies' },
    { name: 'gekoppelde-apps', path: '/_fixtures/account/apps' },
];

const languages = [
    {
        code: 'nl',
        name: 'Nederlands',
        email: 'sam@example.test',
        create: 'Passkey aanmaken',
        download: 'Downloaden',
        next: 'Verder naar OpenCash',
    },
    {
        code: 'en',
        name: 'English',
        email: 'sam.proef@example.test',
        create: 'Create passkey',
        download: 'Download',
        next: 'Continue to OpenCash',
    },
] as const;

/** Ten fixed codes in the shape of a real one, 30 hex digits in groups of five. */
const sampleCodes = Array.from({ length: 10 }, (_, i) =>
    createHash('sha256')
        .update(`herstelcode ${i}`)
        .digest('hex')
        .slice(0, 30)
        .replace(/.{5}(?!$)/g, '$& '),
);

/** Encodes a PNG as WebP in the browser, so no image tool has to be installed. */
async function webp(page: Page, png: Buffer) {
    const encoded = await page.evaluate(
        async ({ source, maxHeight }) => {
            const image = new Image();
            image.src = `data:image/png;base64,${source}`;
            await image.decode();
            const canvas = document.createElement('canvas');
            canvas.width = image.naturalWidth;
            // A long page is cut at twice the viewport; the top shows where the reader is.
            canvas.height = Math.min(image.naturalHeight, maxHeight);
            canvas.getContext('2d')?.drawImage(image, 0, 0);
            return canvas.toDataURL('image/webp', 0.9).split(',')[1] ?? '';
        },
        { source: png.toString('base64'), maxHeight: desktop.height * 2 },
    );
    return Buffer.from(encoded, 'base64');
}

/**
 * Turns every CSS transition off. A shot taken after a transition, such as the focus ring that fades
 * in, now and then keeps a paint from its last frames, a level off at the anti-aliased edges, and the
 * WebP encoder turns that into a different file.
 */
function withoutTransitions() {
    addEventListener('DOMContentLoaded', () => {
        const style = document.createElement('style');
        style.textContent = '*, *::before, *::after { transition: none !important; }';
        document.head.append(style);
    });
}

test.skip(!process.env.OPENCASH_MANUAL_SCREENSHOTS, 'makes the manual screenshots only when asked');

for (const language of languages) {
    test(`the manual screenshots in ${language.name}`, async ({ page, context }, testInfo) => {
        test.skip(testInfo.project.name !== 'light', 'the manual shows the light theme');
        test.setTimeout(600_000);
        await context.addInitScript(withoutTransitions);
        const encoder = await context.newPage();
        mkdirSync(path.join(folder, language.code), { recursive: true });
        const save = async (name: string, size = desktop, window = false) => {
            // A modal dialog takes the page's heading out of the accessibility tree, not off the screen.
            await expect(page.locator('h1').first()).toBeVisible();
            await page.waitForLoadState('networkidle');
            // Inertia's progress bar fades out after a visit; caught halfway it lands in the shot.
            await expect(page.locator('#nprogress')).toHaveCount(0);
            // The fixture pages add a sidebar group of their own, which the real app does not have.
            await page.evaluate(() =>
                document.querySelector('a[href="/_fixtures/components"]')?.closest('[data-sidebar="group"]')?.remove(),
            );
            const png = window
                ? await page.screenshot({ animations: 'disabled' })
                : await fullPage(page, size.width, size.height);
            writeFileSync(path.join(folder, language.code, `${name}.webp`), await webp(encoder, png));
            await page.setViewportSize(desktop);
        };

        await page.setViewportSize(desktop);
        await page.goto('/');
        if (language.code === 'en') await chooseLanguage(page, 'English');

        for (const shot of shots) {
            const sizes = shot.sizes ?? ['desktop'];
            if (sizes.includes('desktop')) {
                await page.goto(shot.path);
                await shot.act?.(page);
                await save(shot.name, desktop, shot.window);
            }
            if (sizes.includes('phone')) {
                await page.setViewportSize(phone);
                await page.goto(shot.path);
                await shot.act?.(page);
                await save(`${shot.name}-telefoon`, phone);
            }
        }

        await page.goto('/sign-in');
        await save('inloggen');

        const { link } = invite(testInfo, { email: language.email });
        await authenticator(page, { transport: 'internal' });
        await page.goto(link);
        await save('passkey-aanmaken');
        await page.getByRole('button', { name: language.create }).click();
        await expect(page.getByRole('button', { name: language.download })).toBeVisible();
        // The server makes new codes every run; the manual shows the same sample codes each time.
        await page
            .locator('ol > li')
            .evaluateAll(
                (items, codes) => items.forEach((item, i) => (item.textContent = codes[i] ?? '')),
                sampleCodes,
            );
        await save('herstelcodes');
        const downloading = page.waitForEvent('download');
        await page.getByRole('button', { name: language.download }).click();
        await downloading;
        await page.getByRole('button', { name: language.next }).click();
        await expect(page).toHaveURL(/\/home$/);
    });
}
