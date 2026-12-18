// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('Herhalen saves a booking that waits in Te verwerken until it is booked', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await page.getByRole('button', { name: 'Nieuwe boeking', exact: true }).first().click();
    const category = page.getByRole('combobox', { name: /Categorie/ }).first();
    await category.fill('4300');
    await page.getByRole('option', { name: /4300/ }).click();
    await page
        .getByRole('textbox', { name: /Bedrag/ })
        .first()
        .fill('250');
    await page.getByLabel('Omschrijving').fill('Huur opslag');
    await page.getByRole('button', { name: 'Herhalen' }).click();

    const dialog = page.getByRole('dialog', { name: 'Boeking herhalen' });
    await expect(dialog.getByRole('combobox', { name: 'Hoe vaak' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'boeking-herhalen');
    await dialog.getByRole('button', { name: 'Opslaan' }).click();

    await expect(page.getByRole('heading', { level: 1, name: 'Terugkerend' })).toBeVisible();
    await expect(page.getByRole('cell', { name: 'Huur opslag Geld uit' })).toBeVisible();
    await expect(page.getByRole('cell', { name: 'Elke maand' })).toBeVisible();
    await expect(page.getByRole('cell', { name: '€ 250,00' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'terugkerend');

    // Its first date is today, so it waits in Te verwerken; nothing is booked yet.
    await page
        .getByRole('link', { name: /Te verwerken/ })
        .first()
        .click();
    await expect(page.getByRole('heading', { name: 'Terugkerende boekingen' })).toBeVisible();
    await expect(page.getByText('Huur opslag', { exact: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'te-verwerken-terugkerend');

    await page.getByRole('button', { name: 'Boeken: Huur opslag' }).click();
    await expect(page.getByLabel('Omschrijving')).toHaveValue('Huur opslag');
    await expect(page.getByRole('button', { name: 'Herhalen' })).toHaveCount(0);
    await page.getByRole('button', { name: 'Boeken' }).click();

    await expect(page.getByRole('heading', { level: 1, name: 'Boekingen' })).toBeVisible();
    await expect(page.getByRole('cell', { name: /Huur opslag/ })).toBeVisible();
    await page
        .getByRole('link', { name: /Te verwerken/ })
        .first()
        .click();
    await expect(page.getByRole('heading', { name: 'Terugkerende boekingen' })).toHaveCount(0);

    // Kopiëren opens the form filled in with the entry's lines, as a memoriaal of today.
    await page.getByRole('link', { name: 'Boekingen' }).first().click();
    await page.getByRole('link', { name: 'Boeking 2026-0001 openen' }).first().click();
    await page.getByRole('button', { name: 'Kopiëren' }).click();
    await expect(page.getByRole('tab', { name: 'Memoriaal', selected: true })).toBeVisible();
    await expect(page.getByLabel('Omschrijving')).toHaveValue('Huur opslag');
    await expect(page.getByText('In balans')).toBeVisible();
    await expectNoAxeViolations(page);
});

test('the recurring bookings page in English', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);
    // The user menu in the sidebar chooses the language.
    await page.goto('/boekingen/terugkerend');
    await page.locator('[data-sidebar=footer]').getByRole('button').first().click();
    await page.getByRole('menuitem', { name: 'Taal' }).click();
    await page.getByRole('menuitemradio', { name: 'English' }).click();
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await expect(page.getByRole('heading', { level: 1, name: 'Recurring' })).toBeVisible();
    await expect(page.getByText('No recurring bookings')).toBeVisible();
    await expectNoAxeViolations(page);
});
