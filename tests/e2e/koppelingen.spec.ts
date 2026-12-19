// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester starts connecting Mollie and lands at Mollie with the scopes', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('link', { name: 'Koppelingen' }).click();

    await expect(page.getByText('Betalingen en uitbetalingen van jullie Mollie-account.')).toBeVisible();
    // The journeys run without a Ponto client certificate, so the bank link is not offered.
    await expect(page.getByText('Ponto is op deze server niet ingesteld.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Koppelen met Ponto' })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'koppelingen');

    // Mollie's own page is out of reach of the journey: the browser stops at its address.
    let authorize: URL | undefined;
    await page.route('https://my.mollie.com/**', async (route) => {
        authorize = new URL(route.request().url());
        await route.fulfill({ status: 200, contentType: 'text/html', body: '<title>Mollie</title>' });
    });
    await page.getByRole('button', { name: 'Koppelen met Mollie' }).click();
    await expect(page).toHaveTitle('Mollie');
    expect(authorize?.pathname).toBe('/oauth2/authorize');
    expect(authorize?.searchParams.get('client_id')).toBe('app_SyntheticE2e');
    expect(authorize?.searchParams.get('redirect_uri')).toMatch(/\/integrations\/mollie\/callback$/);
    expect(authorize?.searchParams.get('scope')).toContain('settlements.read');

    // Back without an answer this session started, nothing is connected.
    await page.goto('/integrations/mollie/callback?code=auth_Synthetic&state=forged');
    await expect(page.getByText('Dit antwoord van Mollie hoort bij geen koppeling van deze sessie.')).toBeVisible();
    await expectNoAxeViolations(page);
});

test('a Congressus key with a space is refused before Congressus is asked', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/settings/koppelingen');

    const key = page.getByLabel('API-sleutel');
    await expect(key).toHaveAttribute('type', 'password');
    await key.fill('two parts');
    await page.getByRole('button', { name: 'Opslaan' }).click();
    await expect(page.getByText('Plak de API-sleutel uit Congressus Manager, zonder spaties.')).toBeVisible();
    await expect(key).toHaveAttribute('aria-invalid', 'true');
    await expectNoAxeViolations(page);
});
