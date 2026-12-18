// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('a vereniging whose membership reveals a special category invites once its ground is recorded', async ({
    page,
}, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/settings/users');
    const invite = page.getByRole('button', { name: 'Uitnodigen' });
    await expect(invite).toBeVisible();

    await page.getByRole('switch', { name: /geloof, politieke voorkeur/ }).click();
    await expect(page.getByText('Uitnodigen kan zodra de grondslag is vastgelegd.')).toBeVisible();
    await expect(invite).toHaveCount(0);
    await page.getByRole('button', { name: 'Vastleggen' }).click();
    await expect(page.getByText('Kies de grondslag.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'bijzondere-gegevens');

    await page.getByRole('combobox', { name: 'Grondslag' }).click();
    await page.getByRole('option', { name: /Uitdrukkelijke toestemming/ }).click();
    await page.getByRole('button', { name: 'Vastleggen' }).click();
    await expect(page.getByText(/vastgelegd door/)).toBeVisible();
    await expect(invite).toBeVisible();
    await expectNoAxeViolations(page);
});
