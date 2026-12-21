// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test, type Page } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, clickThrough, invite, screenshot, seedCast } from './session';

/** Enrols a new vereniging's penningmeester in `page` and returns the passkey. */
async function enrol(page: Page, testInfo: Parameters<typeof invite>[0]) {
    const { link } = invite(testInfo);
    const key = await authenticator(page, { transport: 'internal' });
    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    const downloading = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await downloading;
    await clickThrough(page.getByRole('button', { name: 'Verder naar OpenCash' }));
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
        await clickThrough(page.getByRole('menuitem', { name: menuitem, exact: true }));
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

test('after "Uitloggen" the back button shows no page of the session', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    await enrol(page, testInfo);
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Gebruikers en rollen' }));
    await expect(page.getByRole('heading', { level: 2, name: 'Gebruikers en rollen' })).toBeVisible();

    await page.getByRole('button', { name: /Sam Proef sam\.proef-/ }).click();
    await clickThrough(page.getByRole('menuitem', { name: 'Uitloggen', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();

    await page.goBack();
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();
    await expect(page.getByText('Gebruikers en rollen')).toHaveCount(0);
    await expect(page.getByText('Sam Proef')).toHaveCount(0);
    await expectNoAxeViolations(page);
});

test("a revoked role sends its holder's open tab to the sign-in page", async ({ page, browser }, testInfo) => {
    test.setTimeout(180_000);
    const { invitations } = seedCast();
    const link = (role: string) => invitations.find((invitation) => invitation.role === role)?.link ?? '';

    /** Enrols the seeded user of `role` in `tab` through the invitation. */
    const enrolAs = async (tab: Page, role: string) => {
        const key = await authenticator(tab, { transport: 'internal' });
        await tab.goto(link(role));
        await tab.getByRole('button', { name: 'Passkey aanmaken' }).click();
        await tab.getByRole('button', { name: 'Downloaden' }).click();
        await clickThrough(tab.getByRole('button', { name: 'Verder naar OpenCash' }));
        await expect(tab.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
        await key.verifies(false);
    };

    await enrolAs(page, 'penningmeester');
    // Bo signs in to the bestuur in a browser of her own and keeps the overview open.
    const bo = await (await browser.newContext({ colorScheme: testInfo.project.use.colorScheme })).newPage();
    await enrolAs(bo, 'bestuur');

    await page.goto('/settings/users');
    const row = page.getByRole('row', { name: /Bo Bestuur/ });
    await row.getByRole('button', { name: 'Acties voor Bo Bestuur' }).click();
    await page.getByRole('menuitem', { name: 'Rol intrekken' }).click();
    await clickThrough(page.getByRole('button', { name: 'Rol intrekken' }));
    await expect(row.getByText('Declaratie-indiener').filter({ visible: true })).toBeVisible();

    // Her tab learns it on the next focus, without a click.
    await bo.bringToFront();
    await bo.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(bo.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();
    await expect(bo).toHaveURL(/\/sign-in$/);
    await expect(bo.getByText('Studievereniging Proef')).toHaveCount(0);
    await expectNoAxeViolations(bo);
    await screenshot(bo, testInfo, 'rol-ingetrokken-andere-browser');
});
