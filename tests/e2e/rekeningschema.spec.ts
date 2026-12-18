// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

import { expect, test } from '@playwright/test';

import { expectNoAxeViolations } from './axe';
import { screenshot, signInAsPenningmeester } from './session';

test('the penningmeester reads the chart of accounts on its RGS codes', async ({ page }, testInfo) => {
    test.setTimeout(120_000);
    await signInAsPenningmeester(page, testInfo);

    await page.getByRole('link', { name: 'Instellingen' }).click();
    await page.getByRole('navigation', { name: 'Onderdelen' }).getByRole('link', { name: 'Rekeningschema' }).click();
    await expect(page.getByRole('heading', { level: 2, name: 'Rekeningschema' })).toBeVisible();
    const lustrum = page.getByRole('row', { name: /0510 Bestemmingsreserve lustrum/ });
    await expect(lustrum).toContainText('BEivBerBer');
    // No later RGS release is loaded, so no move waits.
    await expect(page.getByRole('button', { name: 'Overstap bevestigen' })).toHaveCount(0);
    await expectNoAxeViolations(page);
    await screenshot(page, testInfo, 'rekeningschema');
});

test('the penningmeester chooses a code for each account a later RGS release leaves open', async ({ page }) => {
    await page.goto('/_fixtures/rekeningschema');
    await expect(page.getByText('RGS 3.10 staat klaar')).toBeVisible();

    const split = page.getByRole('combobox', { name: '4200 Huur verenigingsruimte (nu WBedHuiBeh)' });
    await split.click();
    await expect(page.getByRole('option')).toHaveCount(2);
    await page.getByRole('option', { name: 'WBedHuiLee' }).click();
    await expect(split).toHaveValue('WBedHuiLee');

    const unmapped = page.getByRole('combobox', { name: '4290 Overige huisvestingskosten (nu WBedHuiOhvOhv)' });
    await unmapped.fill('WBedHuiOnt');
    await page.getByRole('option', { name: 'WBedHuiOnt', exact: true }).click();
    await expect(unmapped).toHaveValue('WBedHuiOnt');
    await expectNoAxeViolations(page);
    await expect(page.getByRole('button', { name: 'Overstap bevestigen' })).toBeEnabled();

    await page.goto('/_fixtures/rekeningschema?state=bevestigd');
    await expect(page.getByText('Vanaf het volgende boekjaar: RGS 3.10')).toBeVisible();
    await expect(page.getByRole('button', { name: 'Keuze opslaan' })).toBeVisible();

    await page.goto('/_fixtures/rekeningschema?role=bestuur');
    await expect(page.getByText('RGS 3.10 staat klaar')).toBeVisible();
    await expect(page.getByRole('combobox')).toHaveCount(0);
});
