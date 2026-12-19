// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot } from './session';

test('the penningmeester confirms all proposals at once besides one by one', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/congressus-rollen');
    await expect(page.getByRole('button', { name: 'Alles bevestigen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Bevestigen', exact: true })).toHaveCount(4);
    await expect(page.getByText('Sam Oudbestuur is sinds')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.goto('/_fixtures/instellingen/congressus-rollen?role=bestuur');
    await expect(page.getByRole('button', { name: 'Alles bevestigen' })).toHaveCount(0);

    await page.goto('/_fixtures/instellingen/congressus-rollen?state=leeg');
    await expect(page.getByRole('button', { name: 'Alles bevestigen' })).toHaveCount(0);
    await expect(page.getByText('Sam Oudbestuur is sinds')).toHaveCount(0);
});

test('the penningmeester picks the treasurer functions and maps the new year of the kascommissie', async ({
    page,
}, testInfo) => {
    await page.goto('/_fixtures/instellingen/congressus-rollen');
    const suggestion = page.getByRole('alert').filter({ hasText: 'Kascommissie 2026-2027 koppelen in plaats van' });
    await expect(suggestion).toBeVisible();
    await expect(suggestion.getByRole('button', { name: 'Koppelen' })).toBeVisible();
    const functions = page.getByLabel('Functies van de penningmeester');
    await expect(functions).toBeVisible();
    await expect(page.getByText('Penningmeester Societeit', { exact: true })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'congressus-rollen-functies');

    await functions.click();
    await expect(page.getByRole('option', { name: 'Secretaris' })).toBeVisible();
    await page.keyboard.press('Escape');

    await page.goto('/_fixtures/instellingen/congressus-rollen?role=bestuur');
    await expect(page.getByText('koppelen in plaats van')).toHaveCount(0);
    await expect(page.getByLabel('Functies van de penningmeester')).toHaveCount(0);
    await expect(page.getByText('Penningmeester Vereniging, Penningmeester Societeit')).toBeVisible();
});
