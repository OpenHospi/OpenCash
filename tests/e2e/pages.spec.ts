// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { chooseLanguage } from './language-menu';

test('the sign-in page asks for the e-mail address only', async ({ page }) => {
    await page.goto('/sign-in');
    await expect(page.getByRole('heading', { level: 1, name: 'Inloggen' })).toBeVisible();
    await expect(page.getByLabel('E-mailadres')).toHaveAttribute('type', 'email');
    await expect(page.locator('input[type=password]')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Verder' })).toBeVisible();
    await expect(page.getByRole('navigation')).toHaveCount(0);
    await expectNoAxeViolations(page);

    await chooseLanguage(page, 'English');
    await expect(page.getByRole('heading', { level: 1, name: 'Sign in' })).toBeVisible();
    await expect(page).toHaveTitle(/^Sign in/);
    await expectNoAxeViolations(page);
});

test('the home page shows its figures in the frame', async ({ page }) => {
    await page.goto('/_fixtures/home');
    await expect(page.getByRole('heading', { level: 1, name: 'Overzicht' })).toBeVisible();
    await expect(page.getByText('€ 12.345,67')).toBeVisible();
    await expect(page.locator('[data-sidebar=sidebar]').getByRole('link', { name: 'Overzicht' })).toHaveAttribute(
        'aria-current',
        'page',
    );
    await expect(page.locator('a[aria-current=page]')).toHaveCount(1);
    await expect(page.getByRole('table', { name: 'Laatste boekingen' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('the tab shows the OpenCash icon', async ({ page, request }) => {
    await page.goto('/');
    const hrefs = await page
        .locator('link[rel=icon], link[rel=apple-touch-icon]')
        .evaluateAll((links) => links.map((link) => link.getAttribute('href') ?? ''));
    expect(hrefs).toEqual(['/favicon.ico', '/favicon.svg', '/apple-touch-icon.png']);
    for (const href of hrefs) {
        expect((await request.get(href)).ok()).toBe(true);
    }
});
