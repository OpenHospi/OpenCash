// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';

test('the penningmeester confirms all proposals at once besides one by one', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/congressus-rollen');
    await expect(page.getByRole('button', { name: 'Alles bevestigen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Bevestigen', exact: true })).toHaveCount(4);
    await expect(page.getByText('Sam Oudbestuur is sinds')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.goto('/_fixtures/instellingen/congressus-rollen?role=bestuur');
    await expect(page.getByRole('button', { name: 'Alles bevestigen' })).toHaveCount(0);

    await page.goto('/_fixtures/instellingen/congressus-rollen?state=leeg');
    await expect(page.getByRole('button', { name: 'Alles bevestigen' })).toHaveCount(0);
    await expect(page.getByText('Sam Oudbestuur is sinds')).toHaveCount(0);
});
