// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: AGPL-3.0-only

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screens } from './screens';

for (const { slug, path } of screens) {
    test(`the ${slug} screen has one h1 and passes the axe scan`, async ({ page }) => {
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 1 })).toHaveCount(1);
        await expect(page.getByRole('main')).toHaveCount(1);
        await expectNoAxeViolations(page);
    });

    test(`the ${slug} screen reflows at 320 px`, async ({ page }) => {
        await page.setViewportSize({ width: 320, height: 640 });
        await page.goto(path);
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
    });
}

for (const path of ['/_fixtures/mail', '/_fixtures/mail?soort=code']) {
    test(`the e-mail ${path} has the OpenCash logo and passes the axe scan`, async ({ page }) => {
        await page.goto(path);
        await expect(page.getByRole('img', { name: 'OpenCash' })).toHaveCount(1);
        await expectNoAxeViolations(page);
    });
}

test('the signup code takes six digits and waits before a new code', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=2');
    const code = page.getByRole('textbox', { name: 'Code uit de e-mail' });
    await code.pressSequentially('12a3456');
    await expect(code).toHaveValue('123456');
    await expect(page.getByRole('button', { name: 'Nieuwe code sturen' })).toBeDisabled();
});

test('a wrong signup code says how many attempts are left', async ({ page }) => {
    await page.goto('/_fixtures/aanmelden?stap=2&code=fout');
    const code = page.getByRole('textbox', { name: 'Code uit de e-mail' });
    await expect(code).toHaveAttribute('aria-invalid', 'true');
    await expect(code).toHaveAccessibleDescription(/Nog 2 pogingen/);
});
