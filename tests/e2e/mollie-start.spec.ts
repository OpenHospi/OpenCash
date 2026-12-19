// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, type Page, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot } from './session';

// The Mollie card; the Ponto card has its own "Ingelezen vanaf" lines with Wijzigen.
function mollie(page: Page) {
    return page
        .locator('[data-slot=card]')
        .filter({ has: page.locator('[data-slot=card-title]', { hasText: /^Mollie/ }) });
}

function change(page: Page) {
    return mollie(page).getByRole('button', { name: 'Wijzigen' });
}

test('the pull reads from the proposed start, which changes until something is booked', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/mollie');
    await expect(mollie(page).getByText('Ingelezen vanaf 1 sep 2026 op 2010 Mollie-saldo')).toBeVisible();
    await expect(change(page)).toBeVisible();

    await page.goto('/_fixtures/instellingen/mollie?state=geboekt');
    await expect(mollie(page).getByText('Ingelezen vanaf 1 sep 2026 op 2010 Mollie-saldo')).toBeVisible();
    await expect(change(page)).toHaveCount(0);

    await page.goto('/_fixtures/instellingen/mollie?role=aspirant');
    await expect(mollie(page).getByText('Ingelezen vanaf 1 sep 2026 op 2010 Mollie-saldo')).toBeVisible();
    await expect(change(page)).toHaveCount(0);
});

test('a start after the proposed day warns and asks why', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/mollie');
    await change(page).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    await expect(dialog.getByLabel('Waarom later?')).toHaveCount(0);
    await dialog.getByLabel('Startdatum').click();
    await page.getByRole('button', { name: /15 september 2026/ }).click();
    await expect(dialog.getByText('Betalingen vóór deze dag tellen buiten OpenCash')).toBeVisible();
    await expect(dialog.getByLabel('Waarom later?')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-start-later');
});

test('without a single Mollie-saldo account the page asks for it only', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/mollie?state=rekening');
    await expect(mollie(page).getByText('Ingelezen vanaf 1 sep 2026', { exact: true })).toBeVisible();
    await expect(page.getByText('Kies de rekening van het Mollie-saldo om de betalingen te boeken.')).toBeVisible();
    await mollie(page).getByRole('button', { name: 'Rekening kiezen' }).click();
    await expect(page.getByRole('dialog').getByLabel('Rekening Mollie-saldo')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-start-rekening');
});

test('the opening shows Mollie beside the books and what it books', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/mollie?state=beginsaldo');
    await expect(mollie(page).getByText('Ingelezen vanaf 1 sep 2026 op 2010 Mollie-saldo')).toBeVisible();
    await expect(page.getByText('€ 172,15')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Beginsaldo boeken' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-beginsaldo');
});

test('an unreachable Mollie shows no amount', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/mollie?state=onbereikbaar');
    await expect(page.getByText('Mollie is niet bereikbaar, dus het beginsaldo is nu niet te lezen.')).toBeVisible();
    await expect(page.getByText(/€/)).toHaveCount(0);
});

test('the penningmeester marks the Mollie profile Congressus uses', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/mollie?state=geboekt');
    const profile = page.getByLabel('Websiteprofiel van Congressus');
    await expect(profile).toHaveValue('pfl_Synthetic01');
    await expect(profile.getByRole('option')).toHaveText([
        'Geen',
        'Synthetische webshop',
        'Synthetische ledenadministratie',
    ]);
    await expect(page.getByRole('button', { name: 'Profiel opslaan' })).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-congressus-profile');
});

test('an unreachable Mollie lists no profile', async ({ page }) => {
    await page.goto('/_fixtures/instellingen/mollie?state=onbereikbaar');
    await expect(
        page.getByText('Mollie is niet bereikbaar, dus de websiteprofielen zijn nu niet te tonen.'),
    ).toBeVisible();
    await expect(page.getByLabel('Websiteprofiel van Congressus')).toHaveCount(0);
});

test('automatic booking shows who turned it on and starts off elsewhere', async ({ page }, testInfo) => {
    await page.goto('/_fixtures/instellingen/mollie?state=geboekt');
    await expect(page.getByRole('switch', { name: 'Automatisch boeken' })).toBeChecked();
    await expect(page.getByText('Aangezet door Sam de Penningmeester op 2 dec 2026')).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-automatic');

    await page.goto('/_fixtures/instellingen/mollie?state=beginsaldo');
    await expect(page.getByRole('switch', { name: 'Automatisch boeken' })).not.toBeChecked();
});

test('automatic booking stands still once its penningmeester steps down', async ({ page }, testInfo) => {
    const still = 'Automatisch boeken staat stil: Sam de Penningmeester is geen penningmeester meer.';
    await page.goto('/_fixtures/instellingen/mollie?state=stilgezet');
    await expect(page.getByText(still)).toBeVisible();
    await expect(page.getByRole('switch', { name: 'Automatisch boeken' })).not.toBeChecked();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'mollie-automatic-still');

    await page.goto('/_fixtures/te-verwerken/mollie?state=stilgezet');
    await expect(page.getByText(still)).toBeVisible();
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'te-verwerken-automatic-still');
});
