// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';

test('the landing page is Dutch by default and switches to English', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('html')).toHaveAttribute('lang', 'nl');
    await expect(page.getByText('Gratis boekhouding voor verenigingen met commissies.')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'English' }).focus();
    await page.keyboard.press('Enter');
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await expect(page.getByText('Free bookkeeping for associations with committees.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Nederlands' })).toBeFocused();
    await expectNoAxeViolations(page);

    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
});

test('the error page follows the language', async ({ page }) => {
    await page.goto('/missing');
    await expect(page.getByRole('heading', { level: 1, name: 'Fout 404' })).toBeVisible();
    await expect(page.getByText('Deze pagina bestaat niet. Controleer het adres.')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'English' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Error 404' })).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await expectNoAxeViolations(page);
});

test('a refused language shows the server message in the page language', async ({ page }) => {
    const submitUnknownLanguage = async (button: string) => {
        await page.locator('input[name="locale"]').evaluate((input: HTMLInputElement) => {
            input.value = 'de';
        });
        await page.getByRole('button', { name: button }).click();
    };

    await page.goto('/');
    await submitUnknownLanguage('English');
    await expect(page.getByRole('alert')).toHaveText('Kies Nederlands of English.');
    await expect(page.locator('html')).toHaveAttribute('lang', 'nl');

    await page.getByRole('button', { name: 'English' }).click();
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await submitUnknownLanguage('Nederlands');
    await expect(page.getByRole('alert')).toHaveText('Choose Nederlands or English.');
});
