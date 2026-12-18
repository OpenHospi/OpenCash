// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot } from './session';

test('a Mollie day opens to its payments with the proposed account', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/te-verwerken/mollie');
    await expect(page.getByRole('heading', { name: 'Mollie' })).toBeVisible();
    await page.getByRole('button', { name: /15 sep 2026/ }).click();
    await expect(page.getByText('Contributie 2026-2027')).toBeVisible();
    await expect(page.getByText('Onthouden', { exact: true })).toBeVisible();
    await expect(page.getByText('Laatste keuze')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-dag');
});

test('the penningmeester books a day with Onthouden per payment', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/te-verwerken/mollie');
    await page.getByRole('button', { name: /15 sep 2026/ }).click();
    await page.getByRole('button', { name: /Mollie .* boeken/ }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByRole('checkbox', { name: 'Onthouden' })).toHaveCount(3);
    await expect(dialog.getByRole('button', { name: 'Bevestigen' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-dag-boeken');
});

test('a refund of a booked payment keeps its account', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken/mollie');
    await page.getByRole('button', { name: /16 sep 2026/ }).click();
    await page.getByRole('button', { name: /Mollie .* boeken/ }).click();
    await expect(page.getByRole('dialog').getByText(/Op de rekening van de betaling: 8100/)).toBeVisible();
    await expect(page.getByRole('dialog').getByRole('checkbox')).toHaveCount(0);
});

test('the aspirant-penningmeester reads the days and books nothing', async ({ page }) => {
    await page.goto('/_fixtures/te-verwerken/mollie?role=aspirant');
    await page.getByRole('button', { name: /15 sep 2026/ }).click();
    await expect(page.getByText('Ticket gala').first()).toBeVisible();
    await expect(page.getByRole('button', { name: /Mollie .* boeken/ })).toHaveCount(0);
});
