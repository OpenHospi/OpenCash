// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('a penningmeester makes new recovery codes after a fresh sign-in', async ({ page }, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/account/herstelcodes');
    await expect(page.getByRole('heading', { level: 2, name: 'Herstelcodes' })).toBeVisible();
    await expect(page.getByText('10 van 10 codes over')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'account-herstelcodes');

    await page.getByRole('button', { name: 'Nieuwe codes maken' }).click();
    const dialog = page.getByRole('alertdialog', { name: 'Nieuwe herstelcodes maken?' });
    await expect(dialog).toBeVisible();
    await expectNoAxeViolations(page);
    await dialog.getByRole('button', { name: 'Nieuwe codes maken' }).click();
    await expect(page.getByRole('list', { name: 'Herstelcodes' }).getByRole('listitem')).toHaveCount(10);
});

test('a penningmeester sees this session and picks the language and theme', async ({ page }, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/account/sessies');
    const sessions = page.getByRole('list', { name: 'Sessies' });
    await expect(sessions.getByText('Dit apparaat')).toBeVisible();
    await expect(page.getByText('Je bent alleen hier ingelogd.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'account-sessies');

    await page.goto('/account/weergave');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'account-weergave');
    await page.getByRole('radio', { name: 'English' }).check();
    await expect(page.getByRole('heading', { level: 2, name: 'Appearance' })).toBeVisible();
    await page.getByRole('radio', { name: 'Dark' }).check();
    await expect(page.locator('html')).toHaveClass(/dark/);
});
