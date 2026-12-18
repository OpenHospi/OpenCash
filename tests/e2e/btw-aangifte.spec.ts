// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester marks a btw tijdvak as aangegeven and takes the mark off', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Btw en vpb' }).click();
    await page.getByRole('button', { name: 'Ingangsdatum' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await page.getByRole('radio', { name: 'Btw-plichtig', exact: true }).click();
    await page.getByRole('button', { name: 'Status vastleggen' }).click();
    await expect(page.getByRole('heading', { level: 3, name: 'Aangiften' })).toBeVisible();

    await page
        .getByRole('button', { name: /markeren als aangegeven/ })
        .first()
        .click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('button', { name: 'Aangegeven op' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await expectNoAxeViolations(page);
    await dialog.getByRole('button', { name: 'Aangegeven', exact: true }).click();
    await expect(page.getByRole('button', { name: /^Markering weghalen van/ }).first()).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-aangiften');

    await page
        .getByRole('button', { name: /^Markering weghalen van/ })
        .first()
        .click();
    await expect(page.getByRole('cell', { name: 'Niet aangegeven' }).first()).toBeVisible();
});
