// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester marks a btw tijdvak as aangegeven and takes the mark off', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Btw en vpb' }).click();
    await page.getByRole('button', { name: 'Wijzigen' }).click();
    await page.getByRole('button', { name: 'Ingangsdatum' }).click();
    // Btw-plichtig from the first day of the boekjaar, whose first quarter has a vendored form.
    const firstDay = page.locator('[data-day="2026-09-01"]');
    while (!(await firstDay.isVisible())) await page.locator('.rdp-button_previous').click();
    await firstDay.getByRole('button').click();
    await page.getByRole('radio', { name: 'Btw-plichtig', exact: true }).click();
    await clickThrough(page.getByRole('button', { name: 'Status vastleggen' }));
    await expect(page.getByRole('dialog', { name: 'Btw-status' })).toBeHidden();
    await expect(page.getByText('Btw-plichtig', { exact: true })).toBeVisible();

    // The mark sits beside the figures of the tijdvak, under Rapporten, Btw.
    await page.goto('/rapporten/btw?tijdvak=2026-09-01');
    await expect(page.getByText('Niet aangegeven')).toBeVisible();
    await page.getByRole('button', { name: 'Markeren als aangegeven' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('button', { name: 'Aangegeven op' }).click();
    await page.locator('[data-today]').getByRole('button').click();
    await expectNoAxeViolations(page);
    await clickThrough(dialog.getByRole('button', { name: 'Aangegeven', exact: true }));
    await expect(page.getByText(/^Aangegeven op /)).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'btw-aangiften');

    await clickThrough(page.getByRole('button', { name: /^Markering weghalen van/ }));
    await expect(page.getByText('Niet aangegeven')).toBeVisible();
});
