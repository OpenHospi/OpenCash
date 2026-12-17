// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester enters the beginbalans once and reads it back', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('button', { name: 'Beginbalans' }).click();
    await expect(page.getByRole('heading', { level: 1, name: /^Beginbalans / })).toBeVisible();
    await expectNoAxeViolations(page);

    // Boeken waits until debet and credit are equal.
    const book = page.getByRole('button', { name: 'Boeken' });
    await page.getByRole('textbox', { name: /Beginsaldo 1100 / }).fill('1.250,00');
    await page.getByRole('textbox', { name: /Beginsaldo 0500 / }).fill('1.000');
    await expect(page.getByText('Verschil € 250,00')).toBeVisible();
    await expect(book).toBeDisabled();
    await page.getByRole('textbox', { name: /Beginsaldo 0510 / }).fill('250');
    await expect(page.getByText('In balans')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans');
    await book.click();

    await expect(page.getByRole('link', { name: /^Boeking \d{4}-0001$/ })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Boeken' })).toHaveCount(0);
    await expect(page.getByRole('cell', { name: '€ 1.250,00', exact: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'beginbalans-geboekt');
});
