// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, invite, screenshot } from './session';

test('the penningmeester picks an end date and confirms the bewaarplicht', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Export en opzeggen' }).click();
    await expect(page.getByRole('heading', { level: 2, name: 'Export en opzeggen' })).toBeVisible();

    await page.getByRole('button', { name: 'Opzeggen' }).click();
    await expect(page.getByText('Bevestig dat de vereniging haar administratie zelf bewaart.')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'Einddatum' }).click();
    await page.locator(`[data-day="${lastOfThisMonth()}"] button`).click();
    await page.getByRole('checkbox', { name: 'De vereniging bewaart haar administratie zelf, 7 jaar lang' }).click();
    await page.getByRole('button', { name: 'Opzeggen' }).click();
    await expect(page.getByText(/^Laatste dag: /)).toBeVisible();
    await expect(page.getByRole('button', { name: 'Einddatum verzetten' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'opzeggen');
});

// The last day of the month the calendar opens on, today or later, as the form sends it.
function lastOfThisMonth() {
    const today = new Date();
    const last = new Date(today.getFullYear(), today.getMonth() + 1, 0);
    return `${last.getFullYear()}-${String(last.getMonth() + 1).padStart(2, '0')}-${String(last.getDate()).padStart(2, '0')}`;
}
