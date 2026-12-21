// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester renames the vereniging and may add the missing KvK number', async ({ page }, testInfo) => {
    await signInAsPenningmeester(page, testInfo);
    await clickThrough(page.getByRole('link', { name: 'Instellingen' }));
    await expect(page.getByRole('heading', { level: 2, name: 'Algemeen' })).toBeVisible();
    // A vereniging without a KvK number asks the OpenCash team for it once (#1205).
    await expect(page.getByRole('heading', { level: 2, name: 'KvK-nummer toevoegen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Opzoeken' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'instellingen-vereniging');

    // The browser holds back an address without an @; the handler's own refusal has its Rust test.
    const notices = page.getByLabel('Algemeen e-mailadres van de vereniging');
    await notices.fill('geen adres');
    await page.getByRole('button', { name: 'Opslaan' }).click();
    expect(await notices.evaluate((input: HTMLInputElement) => input.validity.typeMismatch)).toBe(true);
    await expect(page.getByRole('status').filter({ hasText: 'Opgeslagen.' })).toHaveCount(0);

    await page.getByLabel('Naam').fill('Studievereniging Proef en Zo');
    await page.getByLabel('Algemeen e-mailadres van de vereniging').fill('bestuur@example.test');
    await clickThrough(page.getByRole('button', { name: 'Opslaan' }));
    await expect(page.getByRole('status').filter({ hasText: 'Opgeslagen.' })).toBeVisible();
    await expect(page.getByText('Studievereniging Proef en Zo').first()).toBeVisible();
});
