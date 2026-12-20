// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester renames the vereniging; the KvK number stays read-only', async ({ page }, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await expect(page.getByRole('heading', { level: 2, name: 'Vereniging' })).toBeVisible();
    await expect(page.getByLabel('KvK-nummer')).toHaveAttribute('readonly', '');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'instellingen-vereniging');

    await page.getByLabel('Adres voor meldingen').fill('geen adres');
    await page.getByRole('button', { name: 'Opslaan' }).click();
    await expect(page.getByText('Vul je e-mailadres in, zoals naam@voorbeeld.nl.')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByLabel('Naam').fill('Studievereniging Proef en Zo');
    await page.getByLabel('Adres voor meldingen').fill('bestuur@example.test');
    await page.getByRole('button', { name: 'Opslaan' }).click();
    await expect(page.getByRole('status').filter({ hasText: 'Opgeslagen.' })).toBeVisible();
    await expect(page.getByText('Studievereniging Proef en Zo').first()).toBeVisible();
});
