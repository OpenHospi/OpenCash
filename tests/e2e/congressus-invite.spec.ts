// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot } from './session';

test('the members of a Congressus status are chosen, and who cannot be invited is not', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/congressus-leden');

    await expect(page.getByRole('heading', { level: 2, name: 'Leden uit Congressus uitnodigen' })).toBeVisible();
    await expect(page.getByRole('checkbox', { name: 'Eva Visser' })).toBeDisabled();
    await expect(page.getByRole('checkbox', { name: 'Sem Bakker' })).toBeDisabled();
    await expect(page.getByText('Heeft al een account')).toBeVisible();
    await expect(page.getByText('Geen e-mailadres')).toBeVisible();
    await expect(page.getByRole('checkbox', { name: 'Noor van Dijk' })).toBeChecked();
    await expect(page.getByRole('button', { name: '2 leden uitnodigen' })).toBeEnabled();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'congressus-leden');

    await page.getByRole('checkbox', { name: 'Noor van Dijk' }).click();
    await expect(page.getByRole('button', { name: '1 lid uitnodigen' })).toBeVisible();
    await page.getByRole('checkbox', { name: 'Alle leden kiezen' }).click();
    await expect(page.getByRole('button', { name: '2 leden uitnodigen' })).toBeVisible();
    await page.getByRole('checkbox', { name: 'Alle leden kiezen' }).click();
    await expect(page.getByRole('button', { name: '0 leden uitnodigen' })).toBeDisabled();
});

test('an unreachable Congressus says so and lists nobody', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/congressus-leden?state=fout');

    await expect(page.getByText('Congressus is niet bereikbaar. Probeer het later opnieuw.')).toBeVisible();
    await expect(page.getByRole('table')).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'congressus-leden-fout');
});
