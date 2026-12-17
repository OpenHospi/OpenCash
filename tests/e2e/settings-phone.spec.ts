// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test, type Page } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, screenshot, seedCast } from './session';

const pages = [
    { path: '/settings/users', heading: 'Gebruikers en rollen', shot: 'instellingen-gebruikers' },
    { path: '/settings/kostenplaatsen', heading: 'Kostenplaatsen', shot: 'instellingen-kostenplaatsen' },
    { path: '/settings/btw', heading: 'Btw en vpb', shot: 'instellingen-btw' },
    { path: '/settings/export', heading: 'Export en opzeggen', shot: 'instellingen-export' },
    { path: '/account/passkeys', heading: 'Passkeys', shot: 'account-passkeys' },
];

/** Fails when the page scrolls sideways, or a table does without a sticky first column to read it by. */
async function expectNoOverflow(page: Page) {
    const overflow = await page.evaluate(() => {
        const wide = (element: Element) => element.scrollWidth > element.clientWidth;
        const main = document.getElementById('main');
        return {
            page: wide(document.documentElement) || (main !== null && wide(main)),
            tables: [...document.querySelectorAll('[data-slot=table-container]')]
                .filter((container) => wide(container) && !container.querySelector('[data-sticky-column]'))
                .map((container) => container.querySelector('caption')?.textContent ?? ''),
        };
    });
    expect(overflow).toEqual({ page: false, tables: [] });
}

test('every settings page fits a phone, with each row action in reach', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    const { invitations } = seedCast();
    await authenticator(page, { transport: 'internal' });
    await page.goto(invitations[0].link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    for (const { path, heading, shot } of pages) {
        await page.setViewportSize({ width: 1440, height: 900 });
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 2, name: heading })).toBeVisible();
        await screenshot(page, testInfo, shot);
        await page.setViewportSize({ width: 390, height: 844 });
        await expectNoOverflow(page);
        await expectNoAxeViolations(page);
    }

    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/settings/users');
    // A long e-mail address wraps only after its @ or a dot, never inside a part.
    const address = page.getByText('mees.van.der.langeadressen@studievereniging-proef.example.test');
    await expect(address).toBeVisible();
    const parts = await address.evaluate((element) =>
        [...element.childNodes]
            .filter((node) => node.nodeType === Node.TEXT_NODE)
            .map((node) => {
                const range = document.createRange();
                range.selectNodeContents(node);
                return new Set([...range.getClientRects()].map((rect) => Math.round(rect.top))).size;
            }),
    );
    expect(parts.length).toBeGreaterThan(1);
    expect(parts.every((lines) => lines === 1)).toBe(true);
    expect((await address.boundingBox())?.height ?? 0).toBeGreaterThan(30);
    const actions = page.getByRole('button', { name: /^Acties voor / });
    await expect(actions).not.toHaveCount(0);
    for (const action of await actions.all()) {
        // The list grows past one screen; a row's action must be whole once the row is scrolled to.
        await action.scrollIntoViewIfNeeded();
        await expect(action).toBeInViewport({ ratio: 1 });
    }

    // On a phone the sections are a select.
    await page.getByRole('combobox', { name: 'Onderdelen' }).click();
    await page.getByRole('option', { name: 'Btw en vpb' }).click();
    await expect(page.getByRole('heading', { level: 2, name: 'Btw en vpb' })).toBeVisible();
    await expect(page.getByRole('cell', { name: 'Vanaf het begin' })).toBeVisible();
    await expect(page.getByRole('radio', { name: 'Niet btw-plichtig' })).toBeChecked();
    await expectNoAxeViolations(page);
});
