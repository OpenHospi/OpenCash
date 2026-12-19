// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester adds a sponsor and books what it owes on its name', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.goto('/relaties');
    await expect(page.getByRole('heading', { level: 1, name: 'Relaties' })).toBeVisible();
    await expectNoAxeViolations(page);
    await page.getByRole('button', { name: 'Relatie toevoegen' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.getByRole('textbox', { name: 'Naam' }).fill('Sponsor Fietsenmaker');
    await dialog.getByRole('combobox', { name: 'Soort' }).click();
    await page.getByRole('option', { name: 'Sponsor' }).click();
    await expectNoAxeViolations(page);
    await dialog.getByRole('button', { name: 'Relatie toevoegen' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Sponsor Fietsenmaker' })).toBeVisible();
    await expectNoAxeViolations(page);

    await page.goto('/boekingen/nieuw');
    await page.getByRole('tab', { name: 'Memoriaal' }).click();
    const accounts = page.getByRole('combobox', { name: /Rekening/ });
    await accounts.nth(0).fill('1200');
    await page.getByRole('option', { name: /1200/ }).click();
    await page.getByRole('combobox', { name: 'Relatie' }).fill('Fiets');
    await page.getByRole('option', { name: 'Sponsor Fietsenmaker' }).click();
    await accounts.nth(1).fill('8200');
    await page.getByRole('option', { name: /8200/ }).click();
    await page.getByRole('textbox', { name: /Debet/ }).first().fill('500');
    await page
        .getByRole('textbox', { name: /Credit/ })
        .nth(1)
        .fill('500');
    await page.getByLabel('Omschrijving').fill('Sponsorcontract');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'relatie-boeken');
    await page.getByRole('button', { name: 'Boeken' }).click();
    await expect(page.getByRole('cell', { name: /Sponsorcontract/ })).toBeVisible();

    await page.goto('/relaties');
    const row = page.getByRole('row', { name: /Sponsor Fietsenmaker/ });
    await expect(row.getByRole('cell', { name: '€ 500,00' })).toBeVisible();
    await screenshot(page, testInfo, 'relaties');
    await row.getByRole('link', { name: 'Sponsor Fietsenmaker' }).click();
    await expect(page.getByRole('link', { name: 'Sponsorcontract' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'relatie');

    await page.goto('/rapporten/openstaande-posten');
    await expect(page.getByRole('heading', { level: 1, name: 'Openstaande posten' })).toBeVisible();
    const open = page.getByRole('row', { name: /Sponsor Fietsenmaker/ });
    await expect(open.getByRole('cell', { name: '€ 500,00' })).toBeVisible();
    await expect(page.getByRole('row', { name: /Totaal/ }).getByRole('cell', { name: '€ 500,00' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'openstaande-posten');
});
