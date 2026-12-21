// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { answered, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester records the purpose and decision of a reserve', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.goto('/rapporten/reserves');
    await expect(page.getByRole('heading', { level: 1, name: 'Reserves' })).toBeVisible();
    await expect(page.getByRole('rowheader', { name: /Bestemmingsreserve lustrum/ })).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'Acties voor Bestemmingsreserve lustrum' }).click();
    await page.getByRole('menuitem', { name: 'Doel en besluit' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('textbox', { name: 'Doel' }).fill('Het lustrum in 2028');
    await dialog.getByRole('radio', { name: 'ALV' }).check();
    await expectNoAxeViolations(page);
    const saved = answered(page, '/rapporten/reserves');
    await dialog.getByRole('button', { name: 'Opslaan' }).click();
    await saved;
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText(/^Besloten door ALV op /)).toBeVisible();

    await page.getByRole('button', { name: 'Verloop Bestemmingsreserve lustrum' }).click();
    await expect(page.getByRole('table', { name: 'Verloop Bestemmingsreserve lustrum' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'reserves');

    await page.goto('/jaarafsluiting');
    await expect(page.getByRole('heading', { level: 2, name: 'Resultaatbestemming' })).toBeVisible();
    await expect(page.getByRole('textbox', { name: /^Onttrekking aan 0510 / })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'resultaatbestemming');
});
