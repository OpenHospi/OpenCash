// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test, type Page } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, invite, screenshot } from './session';

/** Enrols a new vereniging's penningmeester in `page` and returns the passkey. */
async function enrol(page: Page, testInfo: Parameters<typeof invite>[0]) {
    const { link } = invite(testInfo);
    const key = await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
    // The sign-in page would take the passkey from its autofill at once and sign straight back in.
    await key.verifies(false);
    return key;
}

/** Opens a second tab of the same browser on the overview. */
async function secondTab(page: Page) {
    const other = await page.context().newPage();
    await other.goto('/home');
    await expect(other.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
    return other;
}

for (const menuitem of ['Uitloggen', 'Overal uitloggen']) {
    test(`"${menuitem}" in one tab sends the other tab to the sign-in page`, async ({ page }, testInfo) => {
        test.setTimeout(120_000);
        await enrol(page, testInfo);
        const other = await secondTab(page);

        await page.bringToFront();
        await page.getByRole('button', { name: /Sam Proef/ }).click();
        await page.getByRole('menuitem', { name: menuitem, exact: true }).click();
        await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();

        // The other tab leaves without a click, a key or a focus.
        await expect(other.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();
        await expect(other).toHaveURL(/\/sign-in$/);
        await expect(other.getByText('Studievereniging Proef')).toHaveCount(0);
        await expectNoAxeViolations(other);
        await screenshot(other, testInfo, `uitgelogd-andere-tab-${menuitem === 'Uitloggen' ? 'hier' : 'overal'}`);
    });
}

test('a tab notices on focus that its session ended without telling it', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    await enrol(page, testInfo);
    const other = await secondTab(page);

    // A bare request ends every session of the user, as another device does, and tells no tab.
    const ended = await other.evaluate(async () => {
        const token = /(?:^|; )XSRF-TOKEN=([^;]*)/.exec(document.cookie)?.[1] ?? '';
        const response = await fetch('/sessions', {
            method: 'DELETE',
            headers: { 'X-XSRF-TOKEN': decodeURIComponent(token) },
            redirect: 'manual',
        });
        return response.type === 'opaqueredirect' || response.ok;
    });
    expect(ended).toBe(true);
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();

    await page.bringToFront();
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();
    await expect(page).toHaveURL(/\/sign-in$/);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'sessie-beeindigd-bij-focus');
});
