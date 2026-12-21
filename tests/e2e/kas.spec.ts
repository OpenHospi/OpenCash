// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, signInAsPenningmeester } from './session';

test('the penningmeester counts the kas and books the difference with a reason', async ({ page }, testInfo) => {
    test.setTimeout(180_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Boekingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Kas', exact: true }));
    await expect(page.getByRole('heading', { level: 1, name: 'Kas' })).toBeVisible();
    await expect(page.getByText('Nog geen kasopnames')).toBeVisible();
    await expectNoAxeViolations(page);

    const status = page.getByRole('status').filter({ hasText: /verschil/i });
    await page.getByRole('textbox', { name: 'Geteld' }).fill('0');
    await expect(status).toHaveText('Geen verschil');
    await expect(page.getByRole('textbox', { name: 'Reden van het verschil' })).toHaveCount(0);

    await page.getByRole('textbox', { name: 'Geteld' }).fill('12,50');
    await expect(status).toContainText('Verschil');
    await expect(status).toContainText('12,50');
    await clickThrough(page.getByRole('button', { name: 'Kasopname boeken' }));
    await expect(page.getByText('Geef de reden van het verschil.')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('textbox', { name: 'Reden van het verschil' }).fill('Fooi borrel niet geboekt');
    await clickThrough(page.getByRole('button', { name: 'Kasopname boeken' }));
    const row = page.getByRole('row', { name: /Fooi borrel niet geboekt/ });
    await expect(row).toContainText('12,50');
    await clickThrough(row.getByRole('link'));
    await expect(page.getByRole('heading', { level: 1 })).toContainText('Boeking');
    await expect(page.getByRole('main')).toContainText('Kasopname');

    await clickThrough(page.getByRole('link', { name: 'Jaarafsluiting' }));
    await expect(page.getByText(/Kas geteld op/)).toBeVisible();
});

test('the kas fixture shows the counts and no form to the kascommissie', async ({ page }) => {
    await page.goto('/_fixtures/kas?role=kascommissie');
    await expect(page.getByRole('heading', { level: 1, name: 'Kas' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Kasopname boeken' })).toHaveCount(0);
    await expect(page.getByRole('row', { name: /Fooi borrel niet geboekt/ })).toContainText('20,00');
    await expectNoAxeViolations(page);
});
