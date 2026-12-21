// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { chooseLanguage } from './language-menu';
import { clickThrough, screenshot } from './session';
import { app } from './hosts';
import { expectPrimary, withSignupsClosed } from './signups';

// The public site's own host.
test.use({ baseURL: process.env.SITE_URL });

for (const width of [375, 768]) {
    test(`at ${width} px the site menu opens from a button, traps focus and closes`, async ({ page }, testInfo) => {
        await page.setViewportSize({ width, height: 800 });
        await page.goto('/veiligheid');

        const header = page.getByRole('banner');
        await expect(header.getByRole('navigation', { name: 'Site' })).toBeHidden();
        await expect(header.getByRole('link', { name: 'Inloggen' })).toBeHidden();
        const button = header.getByRole('button', { name: 'Menu openen' });
        // The open menu hides the page from assistive technology, so the shift is measured on the element.
        const frame = page.locator('header').first();
        const before = await frame.boundingBox();
        await expectNoAxeViolations(page);
        await screenshot(page, testInfo, `site-menu-closed-${width}`);

        await button.click();
        const menu = page.getByRole('dialog', { name: 'Menu' });
        await expect(menu).toBeVisible();
        await expect(menu.getByRole('link', { name: 'Veiligheid' })).toHaveAttribute('aria-current', 'page');
        await expect(menu.getByRole('link', { name: 'Functies' })).not.toHaveAttribute('aria-current');
        await expect(menu.getByRole('button', { name: /^Taal kiezen/ })).toBeVisible();
        await expect(menu.getByRole('link', { name: 'Inloggen' })).toHaveAttribute('href', app('/sign-in'));
        // scripts/e2e/serve.sh opens the signup: the menu links to it as the one primary button.
        const signUp = menu.getByRole('link', { name: 'Vereniging aanmelden' });
        await expect(signUp).toHaveAttribute('href', app('/aanmelden'));
        await expectPrimary(signUp, true);
        await expectPrimary(menu.getByRole('link', { name: 'Inloggen' }), false);
        expect(await frame.boundingBox()).toEqual(before);
        await expectNoAxeViolations(page);
        await screenshot(page, testInfo, `site-menu-open-${width}`);

        // Focus stays in the open menu, however far the keyboard goes; the trap's guards hand it back
        // a moment after each Tab.
        for (let step = 0; step < 12; step++) {
            await page.keyboard.press('Tab');
            await expect.poll(() => menu.evaluate((element) => element.contains(document.activeElement))).toBe(true);
        }

        await page.keyboard.press('Escape');
        await expect(menu).toBeHidden();
        await expect(button).toBeFocused();

        await button.click();
        await clickThrough(menu.getByRole('link', { name: 'Functies' }));
        await expect(page).toHaveURL('/functies');
        await expect(page.getByRole('dialog', { name: 'Menu' })).toBeHidden();
    });
}

test('the menu button reads in English and the desktop keeps its tabs', async ({ page }) => {
    await page.setViewportSize({ width: 375, height: 800 });
    await page.goto('/');
    await page.getByRole('button', { name: 'Menu openen' }).click();
    await chooseLanguage(page, 'English');
    await page.keyboard.press('Escape');
    await expect(page.getByRole('button', { name: 'Open the menu' })).toBeVisible();

    await page.setViewportSize({ width: 1280, height: 800 });
    await expect(page.getByRole('button', { name: 'Open the menu' })).toBeHidden();
    const menu = page.getByRole('banner').getByRole('navigation', { name: 'Site' });
    await expect(menu.getByRole('link', { name: 'Features' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('while the signup is closed, the menu marks it as coming and signing in is primary', async ({ page }) => {
    await withSignupsClosed(page);
    await page.setViewportSize({ width: 375, height: 800 });
    await page.goto('/veiligheid');
    await page.getByRole('banner').getByRole('button', { name: 'Menu openen' }).click();
    const menu = page.getByRole('dialog', { name: 'Menu' });
    await expect(menu.getByText('Vereniging aanmelden')).toBeVisible();
    await expect(menu.getByText('Binnenkort', { exact: true })).toBeVisible();
    await expect(menu.getByRole('link', { name: /aanmelden/i })).toHaveCount(0);
    await expectPrimary(menu.getByRole('link', { name: 'Inloggen' }), true);
    await expectNoAxeViolations(page);
});
