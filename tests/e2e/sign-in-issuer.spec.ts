// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { authenticator, invite, screenshot } from './session';

test('the penningmeester adds a sign-in domain and sees the TXT record it needs', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    const { link } = invite(testInfo);
    await authenticator(page, { transport: 'internal' });

    await page.goto(link);
    await page.getByRole('button', { name: 'Passkey aanmaken' }).click();
    await page.getByRole('button', { name: 'Downloaden' }).click();
    await page.getByRole('button', { name: 'Verder naar OpenCash' }).click();
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Inloggen' }).click();

    await expect(page.getByRole('heading', { level: 3, name: 'Uitgever' })).toBeVisible();
    await expect(page.getByRole('textbox', { name: 'Redirect-URI' })).toHaveValue(/\/sign-in\/issuer\/callback$/);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen');

    // An address on a host that does not resolve: the issuer cannot be reached, and nothing is stored.
    await page.getByRole('textbox', { name: 'Website of issuer-URL' }).fill('https://leden.example.invalid');
    await page.getByLabel('Client ID').fill('opencash-app');
    await page.getByLabel('Client secret').fill('synthetic-secret');
    await page.getByRole('button', { name: 'Opslaan' }).click();
    await expect(page.getByText('De uitgever is niet bereikbaar')).toBeVisible();
    await expectNoAxeViolations(page);

    await page.getByRole('button', { name: 'Domein toevoegen' }).click();
    await page.getByLabel('Domein', { exact: true }).fill('gmail.com');
    await page.getByRole('dialog').getByRole('button', { name: 'Domein toevoegen' }).click();
    await expect(page.getByText('Een publiek maildomein')).toBeVisible();
    await page.getByLabel('Domein', { exact: true }).fill('vereniging.example.test');
    await page.getByRole('dialog').getByRole('button', { name: 'Domein toevoegen' }).click();

    await expect(page.getByText('vereniging.example.test', { exact: true })).toBeVisible();
    await expect(page.getByText('Niet geverifieerd')).toBeVisible();
    await expect(
        page.getByText(/_opencash\.vereniging\.example\.test TXT "opencash-domain-verification=/),
    ).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen-domein');

    await page.getByRole('button', { name: 'Controleren' }).click();
    await expect(page.getByRole('alert').filter({ hasText: 'Het TXT-record is (nog) niet gevonden.' })).toBeVisible();
    await expectNoAxeViolations(page);
});

test('a sign-in through the issuer that was not started here lands on the sign-in page with the reason', async ({
    page,
}, testInfo) => {
    await page.goto('/sign-in/issuer/callback?code=c&state=forged');

    await expect(page).toHaveURL(/\/sign-in$/);
    await expect(page.getByText('Inloggen via je vereniging is niet gelukt.')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'inloggen-uitgever-geweigerd');
});
