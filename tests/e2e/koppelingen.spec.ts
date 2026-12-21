// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { clickThrough, screenshot, signInAsPenningmeester } from './session';

test('the penningmeester opens Mollie from its card, connects and lands at Mollie with the scopes', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);
    await page.getByRole('link', { name: 'Instellingen' }).click();
    await clickThrough(page.getByRole('link', { name: 'Koppelingen' }));

    const mollie = page.locator('[data-slot="card"]', { has: page.getByRole('link', { name: 'Mollie' }) });
    await expect(mollie.getByText('Betalingen en uitbetalingen van jullie Mollie-account.')).toBeVisible();
    // The journeys run without a Ponto client certificate, so the bank link is not offered.
    const ponto = page.locator('[data-slot="card"]', { has: page.getByRole('link', { name: 'Ponto' }) });
    await expect(ponto.getByText('Niet ingesteld op deze server.')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Koppelen' })).toHaveCount(0);
    await expectNoAxeViolations(page);

    // Mollie's own page is out of reach of the journey: the browser stops at its address.
    let authorize: URL | undefined;
    await page.route('https://my.mollie.com/**', async (route) => {
        authorize = new URL(route.request().url());
        await route.fulfill({ status: 200, contentType: 'text/html', body: '<title>Mollie</title>' });
    });
    await mollie.getByRole('link', { name: 'Mollie' }).click();
    await expect(page).toHaveURL(/\/settings\/koppelingen\/mollie$/);
    await page.getByRole('button', { name: 'Koppelen' }).click();
    await expect(page).toHaveTitle('Mollie');
    expect(authorize?.pathname).toBe('/oauth2/authorize');
    expect(authorize?.searchParams.get('client_id')).toBe('app_SyntheticE2e');
    expect(authorize?.searchParams.get('redirect_uri')).toMatch(/\/integrations\/mollie\/callback$/);
    expect(authorize?.searchParams.get('scope')).toContain('settlements.read');

    // Back without an answer this session started, nothing is connected and Mollie's page says so.
    await page.goto('/integrations/mollie/callback?code=auth_Synthetic&state=forged');
    await expect(page).toHaveURL(/\/settings\/koppelingen\/mollie$/);
    await expect(page.getByText('Dit antwoord van Mollie hoort bij geen koppeling van deze sessie.')).toBeVisible();
    await expect(page.getByText('Niet gekoppeld')).toBeVisible();
    await expectNoAxeViolations(page);
});

test('Congressus connects through a dialog that refuses a key with a space before Congressus is asked', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/settings/koppelingen');

    const congressus = page.locator('[data-slot="card"]', { has: page.getByRole('link', { name: 'Congressus' }) });
    await congressus.getByRole('link', { name: 'Congressus' }).click();
    await expect(page.getByLabel('API-sleutel')).toHaveCount(0);
    await page.getByRole('button', { name: 'Koppelen' }).click();
    const dialog = page.getByRole('dialog', { name: 'Koppelen met Congressus' });
    const key = dialog.getByLabel('API-sleutel');
    await expect(key).toHaveAttribute('type', 'password');
    await expect(dialog.getByRole('link', { name: 'Waar maak ik de sleutel?' })).toHaveAttribute(
        'href',
        /support\.congressus\.nl/,
    );
    await key.fill('two parts');
    await clickThrough(dialog.getByRole('button', { name: 'Opslaan' }));
    await expect(dialog.getByText('Plak de API-sleutel uit Congressus Manager, zonder spaties.')).toBeVisible();
    await expect(key).toHaveAttribute('aria-invalid', 'true');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'koppelingen-congressus-dialog');
});

test('the catalogue shows one card per integration with its status, and each card opens its page', async ({
    page,
}, testInfo) => {
    await page.goto('/_fixtures/instellingen/koppelingen');
    const card = (name: string) => page.locator('[data-slot="card"]', { has: page.getByRole('link', { name }) });
    await expect(card('Mollie').getByText('Gekoppeld')).toBeVisible();
    await expect(card('Ponto').getByText('Actie nodig')).toBeVisible();
    await expect(card('Congressus').getByText('Niet gekoppeld')).toBeVisible();
    await expect(card('Congressus').getByRole('button')).toHaveCount(0);
    // OpenCash reads members and sales invoices from Congressus, never payments.
    await expect(card('Congressus')).toContainText('Leden en verkoopfacturen uit Congressus.');
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'koppelingen-catalogus');

    await clickThrough(card('Ponto').getByRole('link', { name: 'Ponto' }));
    await expect(page).toHaveURL(/\/_fixtures\/instellingen\/ponto$/);
    await expect(page.getByRole('list', { name: 'Rekeningen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Ontkoppelen' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'koppelingen-ponto');
});

test('each integration page shows its status and actions', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/ponto?state=vernieuwen');
    await expect(page.getByText('Actie nodig')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Toestemming vernieuwen' })).toBeVisible();

    await page.goto('/_fixtures/instellingen/ponto?state=inlezen');
    await expect(page.getByRole('status').filter({ hasText: 'Bezig met inlezen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Nu verversen' })).toBeDisabled();

    await page.goto('/_fixtures/instellingen/congressus');
    await expect(page.getByText('42 facturen gelezen', { exact: false })).toBeVisible();
    await expect(page.getByText('Factuur 1017: het veld price_incl ontbreekt of klopt niet')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Nu ophalen' })).toBeVisible();
    await page.getByRole('button', { name: 'Vervangen' }).click();
    await expect(page.getByRole('dialog', { name: 'Koppelen met Congressus' })).toBeVisible();
    await expectNoAxeViolations(page);
    await page.keyboard.press('Escape');
    await screenshot(page, testInfo, 'koppelingen-congressus');

    await page.goto('/_fixtures/instellingen/congressus?state=leeg');
    await expect(page.getByText('Niet gekoppeld')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Koppelen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Ontkoppelen' })).toHaveCount(0);

    await page.goto('/_fixtures/instellingen/mollie?role=aspirant');
    await expect(page.getByRole('button', { name: 'Ontkoppelen' })).toHaveCount(0);
    await screenshot(page, testInfo, 'koppelingen-mollie');
});

test('a webhook Mollie refused shows a notice, and only the penningmeester retries it', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/mollie');
    await expect(page.getByText('Mollie meldt nieuwe betalingen niet direct', { exact: false })).toHaveCount(0);

    await page.goto('/_fixtures/instellingen/mollie?state=zonder-webhook');
    await expect(page.getByText('Mollie meldt nieuwe betalingen niet direct', { exact: false })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Opnieuw proberen' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'koppelingen-mollie-webhook');

    await page.goto('/_fixtures/instellingen/mollie?state=zonder-webhook&role=aspirant');
    await expect(page.getByText('Mollie meldt nieuwe betalingen niet direct', { exact: false })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Opnieuw proberen' })).toHaveCount(0);
});

test('the Recommand page shows the Peppol ID, no webhook to copy, and why fetching stops', async ({
    page,
}, testInfo) => {
    await page.goto('/_fixtures/instellingen/recommand');
    await expect(page.getByText('Ontvangt op 0106:12345678')).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Niet ingelezen' })).toBeVisible();
    await expect(page.getByRole('textbox')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Nu ophalen' })).toBeEnabled();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'koppelingen-recommand');

    await page.goto('/_fixtures/instellingen/recommand?role=aspirant');
    await expect(page.getByRole('button', { name: 'Nu ophalen' })).toHaveCount(0);

    await page.goto('/_fixtures/instellingen/recommand?state=ophalen');
    await expect(page.getByRole('status').filter({ hasText: 'Bezig met ophalen' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Nu ophalen' })).toBeDisabled();

    await page.goto('/_fixtures/instellingen/recommand?state=opnieuw');
    await expect(page.getByText('Actie nodig')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Opnieuw koppelen' })).toBeVisible();

    await page.goto('/_fixtures/instellingen/recommand?state=onbereikbaar');
    await expect(page.getByText('Recommand was bij de laatste ophaalronde niet bereikbaar.')).toBeVisible();

    await page.goto('/_fixtures/instellingen/recommand?state=geen-kvk');
    await expect(page.getByText('Peppol vraagt een KvK-nummer of btw-id', { exact: false })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Koppelen' })).toHaveCount(0);
    await expectNoAxeViolations(page);
});

test('the penningmeester switches the MCP-koppeling on, sees no apps yet and switches it off after a confirmation', async ({
    page,
}, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);
    await page.goto('/settings/koppelingen');

    const mcp = page.locator('[data-slot="card"]', { has: page.getByRole('link', { name: 'MCP-koppeling' }) });
    await expect(mcp.getByText('Uit')).toBeVisible();
    await clickThrough(mcp.getByRole('link', { name: 'MCP-koppeling' }));
    await expect(page).toHaveURL(/\/settings\/koppelingen\/mcp$/);

    const toggle = page.getByRole('switch', { name: 'MCP-koppeling' });
    await expect(toggle).not.toBeChecked();
    await clickThrough(toggle);
    await expect(toggle).toBeChecked();
    await expect(page.getByText('Nog geen gekoppelde apps.')).toBeVisible();
    await expectNoAxeViolations(page);

    await toggle.click();
    const confirm = page.getByRole('alertdialog', { name: 'MCP-koppeling uitzetten?' });
    await expect(confirm).toBeVisible();
    await expectNoAxeViolations(page);
    await clickThrough(confirm.getByRole('button', { name: 'Uitzetten' }));
    await expect(toggle).not.toBeChecked();
    await expect(page.getByText('Nog geen gekoppelde apps.')).toHaveCount(0);

    await page.goto('/account/apps');
    await expect(page.getByText('Je hebt geen apps gekoppeld.')).toBeVisible();
    await expectNoAxeViolations(page);
});
