// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot } from './session';

test('a start after the proposed day warns and asks why', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/mollie');
    await expect(page.getByLabel('Waarom later?')).toHaveCount(0);
    await page.getByLabel('Startdatum').click();
    await page.getByRole('button', { name: /15 september 2026/ }).click();
    await expect(page.getByText('Betalingen vóór deze dag tellen buiten OpenCash')).toBeVisible();
    await expect(page.getByLabel('Waarom later?')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-start-later');
});

test('the opening shows Mollie beside the books and what it books', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/mollie?state=beginsaldo');
    await expect(page.getByText('Vanaf 1 sep 2026 op 2010 Mollie-saldo')).toBeVisible();
    await expect(page.getByText('€ 172,15')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Beginsaldo boeken' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-beginsaldo');
});

test('an unreachable Mollie shows no amount', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/mollie?state=onbereikbaar');
    await expect(page.getByText('Mollie is niet bereikbaar, dus het beginsaldo is nu niet te lezen.')).toBeVisible();
    await expect(page.getByText(/€/)).toHaveCount(0);
});
