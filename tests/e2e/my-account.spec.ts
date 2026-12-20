// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('a penningmeester changes the name and asks a new e-mail address', async ({ page }, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/account/profiel');
    await expect(page.getByRole('heading', { level: 2, name: 'Profiel' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'account-profiel');

    const name = page.getByLabel('Naam');
    await name.fill('Sam Synthetisch');
    await page.getByRole('button', { name: 'Opslaan' }).click();
    await expect(page.getByRole('status').filter({ hasText: 'Opgeslagen.' })).toBeVisible();
    await expect(name).toHaveValue('Sam Synthetisch');

    await page.getByLabel('Nieuw e-mailadres').fill('nieuw@example.test');
    await page.getByRole('button', { name: 'Bevestigingslink sturen' }).click();
    await expect(page.getByText('We stuurden een link naar nieuw@example.test.', { exact: false })).toBeVisible();
    await expectNoAxeViolations(page);
});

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
    await page.getByRole('radio', { name: 'English' }).click();
    await expect(page.getByRole('heading', { level: 2, name: 'Appearance' })).toBeVisible();
    await page.getByRole('radio', { name: 'Dark' }).click();
    await expect(page.locator('html')).toHaveClass(/dark/);
});
