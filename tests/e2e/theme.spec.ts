// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';

const options = [
    { label: 'Systeem', theme: null },
    { label: 'Licht', theme: 'light' },
    { label: 'Donker', theme: 'dark' },
] as const;

for (const { label, theme } of options) {
    test(`Weergave › ${label} sets the theme and keeps it after a reload`, async ({ page }, info) => {
        const dark = theme === 'dark' || (theme === null && info.project.name === 'dark');
        const html = page.locator('html');
        await page.goto('/_fixtures/account/weergave');
        await page.getByRole('radio', { name: label }).click();
        await page.reload();
        await expect(page.getByRole('radio', { name: label })).toBeChecked();
        if (theme === null) {
            await expect(html).not.toHaveAttribute('data-theme');
        } else {
            await expect(html).toHaveAttribute('data-theme', theme);
        }
        await expect(html).toHaveClass(dark ? /\bdark\b/ : /^(?!.*\bdark\b)/);
    });
}

test('the user menu switches the theme, and a page without a session follows it', async ({ page }) => {
    await page.goto('/_fixtures/home');
    await page.getByRole('button', { name: /Sam de Penningmeester/ }).click();
    await page.getByRole('menuitem', { name: 'Thema' }).focus();
    await page.keyboard.press('ArrowRight');
    await expect(page.getByRole('menuitemradio', { name: 'Systeem' })).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await expectNoAxeViolations(page);
    await page.goto('/');
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark');
    await expect(page.locator('html')).toHaveClass(/\bdark\b/);
    await expectNoAxeViolations(page);
});

test('a settings nav item shows a tint on hover and no underline', async ({ page }) => {
    await page.goto('/_fixtures/account/profiel');
    const item = page.getByRole('navigation', { name: 'Onderdelen' }).getByRole('link', { name: 'Passkeys' });
    const before = await item.evaluate((element) => getComputedStyle(element).backgroundColor);
    await item.hover();
    await expect.poll(() => item.evaluate((element) => getComputedStyle(element).backgroundColor)).not.toBe(before);
    await expect(item).toHaveCSS('text-decoration-line', 'none');
});
